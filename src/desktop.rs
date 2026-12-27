//! Windows desktop integration: the notification-area (tray) icon and its
//! balloon notifications, hiding/showing the main window, and starting with
//! Windows. Other platforms get no-op versions.

/// What the user did with the tray icon.
pub enum TrayEvent {
    Show,
    Quit,
}

/// Command line flag the autostart entry passes: start hidden in the tray.
pub const TRAY_FLAG: &str = "--tray";

#[cfg(windows)]
pub use win::*;

#[cfg(not(windows))]
pub use other::*;

#[cfg(windows)]
mod win {
    use super::TrayEvent;
    use anyhow::Result;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{
        NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_USER, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
        NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{PCWSTR, w};

    const WM_TRAY: u32 = WM_APP + 1;
    const WM_NOTIFY_PENDING: u32 = WM_APP + 2;
    const ID_SHOW: usize = 1;
    const ID_QUIT: usize = 2;

    static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
    static SENDER: Mutex<Option<async_channel::Sender<TrayEvent>>> = Mutex::new(None);
    /// Notifications waiting for the tray thread: title, body, and whether a
    /// click on it opens the window.
    static PENDING: Mutex<Vec<(String, String, bool)>> = Mutex::new(Vec::new());
    /// Whether the notification on screen now opens the window when clicked.
    /// Windows reports swiping a notification away as a click too, so a
    /// notice with nothing to open must not bring the window up.
    static OPEN_ON_CLICK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    /// Copies `s` into a fixed UTF-16 buffer, cut to fit, NUL-terminated.
    fn fill(buf: &mut [u16], s: &str) {
        let mut units: Vec<u16> = s.encode_utf16().take(buf.len() - 1).collect();
        units.push(0);
        buf[..units.len()].copy_from_slice(&units);
    }

    fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        }
    }

    fn send(event: TrayEvent) {
        if let Some(tx) = SENDER.lock().unwrap().as_ref() {
            let _ = tx.send_blocking(event);
        }
    }

    fn add_icon(hwnd: HWND) {
        let mut data = icon_data(hwnd);
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        unsafe {
            // Icon resource 1 is the app logo (assets/app.rc).
            let module = GetModuleHandleW(None).unwrap_or_default();
            data.hIcon = LoadImageW(Some(module.into()), PCWSTR(1 as _), IMAGE_ICON, 0, 0, LR_DEFAULTSIZE | LR_SHARED)
                .map(|h| HICON(h.0))
                .unwrap_or_default();
            fill(&mut data.szTip, "Uplech");
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
    }

    fn show_menu(hwnd: HWND) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else { return };
            let show = wide(crate::i18n::l("Göster", "Show"));
            let quit = wide(crate::i18n::l("Çık", "Quit"));
            let _ = AppendMenuW(menu, MF_STRING, ID_SHOW, PCWSTR(show.as_ptr()));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, ID_QUIT, PCWSTR(quit.as_ptr()));
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            // Without this the menu does not close when clicking elsewhere.
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, Some(0), hwnd, None);
            let _ = DestroyMenu(menu);
            match cmd.0 as usize {
                ID_SHOW => send(TrayEvent::Show),
                ID_QUIT => send(TrayEvent::Quit),
                _ => {}
            }
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        static TASKBAR_CREATED: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        let taskbar_created = *TASKBAR_CREATED.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
        match msg {
            WM_TRAY => {
                // NOTIFYICON_VERSION_4: the event is in the low word of lparam.
                match (lparam.0 as u32) & 0xFFFF {
                    WM_LBUTTONUP | 0x400 /* NIN_SELECT */ => send(TrayEvent::Show),
                    0x404 /* NIN_BALLOONUSERCLICK */ if OPEN_ON_CLICK.load(Ordering::Relaxed) => send(TrayEvent::Show),
                    WM_CONTEXTMENU | WM_RBUTTONUP => show_menu(hwnd),
                    _ => {}
                }
                LRESULT(0)
            }
            WM_NOTIFY_PENDING => {
                let pending = std::mem::take(&mut *PENDING.lock().unwrap());
                for (title, body, open_on_click) in pending {
                    OPEN_ON_CLICK.store(open_on_click, Ordering::Relaxed);
                    let mut data = icon_data(hwnd);
                    data.uFlags = NIF_INFO;
                    data.dwInfoFlags = NIIF_USER;
                    fill(&mut data.szInfoTitle, &title);
                    fill(&mut data.szInfo, &body);
                    let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
                }
                LRESULT(0)
            }
            // Explorer restarted: the icon is gone and must be added again.
            m if m == taskbar_created => {
                add_icon(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd)) };
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    /// Adds the tray icon on its own thread; clicks arrive on `tx`.
    pub fn start_tray(tx: async_channel::Sender<TrayEvent>) {
        *SENDER.lock().unwrap() = Some(tx);
        std::thread::spawn(|| unsafe {
            let module = GetModuleHandleW(None).unwrap_or_default();
            let class = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: module.into(),
                lpszClassName: w!("UplechTray"),
                ..Default::default()
            };
            RegisterClassW(&class);
            // A hidden top-level window (not message-only) so it receives TaskbarCreated.
            let Ok(hwnd) = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("UplechTray"),
                w!("UplechTray"),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                None,
                None,
                Some(module.into()),
                None,
            ) else {
                return;
            };
            TRAY_HWND.store(hwnd.0 as isize, Ordering::Relaxed);
            add_icon(hwnd);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }

    /// Removes the tray icon (call before quitting so no ghost icon stays).
    pub fn stop_tray() {
        let hwnd = TRAY_HWND.swap(0, Ordering::Relaxed);
        if hwnd != 0 {
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &icon_data(HWND(hwnd as _))) };
        }
    }

    /// Shows a Windows notification from the tray icon.
    /// A notification that opens the window when clicked.
    pub fn notify(title: &str, body: &str) {
        post(title, body, true);
    }

    /// A notification that only informs: clicking or swiping it away leaves
    /// the window as it is.
    pub fn notify_info(title: &str, body: &str) {
        post(title, body, false);
    }

    fn post(title: &str, body: &str, open_on_click: bool) {
        PENDING.lock().unwrap().push((title.to_owned(), body.to_owned(), open_on_click));
        let hwnd = TRAY_HWND.load(Ordering::Relaxed);
        if hwnd != 0 {
            let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_NOTIFY_PENDING, WPARAM(0), LPARAM(0)) };
        }
    }

    pub fn hide_window(hwnd: isize) {
        let _ = unsafe { ShowWindow(HWND(hwnd as _), SW_HIDE) };
    }

    pub fn show_window(hwnd: isize) {
        let hwnd = HWND(hwnd as _);
        unsafe {
            let _ = ShowWindow(hwnd, if IsIconic(hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(hwnd);
        }
    }

    // ---- Start with Windows ----
    // Installed from MSIX the app has a package identity and uses the
    // manifest's StartupTask; run straight from the exe it uses the
    // HKCU\...\Run key.

    const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
    const RUN_VALUE: PCWSTR = w!("Uplech");
    const STARTUP_TASK_ID: &str = "UplechStartup";

    pub fn is_packaged() -> bool {
        use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
        use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
        let mut len = 0u32;
        unsafe { GetCurrentPackageFullName(&mut len, None) == ERROR_INSUFFICIENT_BUFFER }
    }

    /// Installed by the Microsoft Store, which then also updates it. The
    /// GitHub package has another identity and would install as a second app.
    pub fn from_store() -> bool {
        use windows::ApplicationModel::{Package, PackageSignatureKind};
        Package::Current().and_then(|p| p.SignatureKind()).is_ok_and(|kind| kind == PackageSignatureKind::Store)
    }

    fn startup_task() -> Result<windows::ApplicationModel::StartupTask> {
        Ok(windows::ApplicationModel::StartupTask::GetAsync(&STARTUP_TASK_ID.into())?.join()?)
    }

    pub fn autostart_enabled() -> bool {
        if is_packaged() {
            use windows::ApplicationModel::StartupTaskState;
            return startup_task()
                .and_then(|t| Ok(t.State()?))
                .is_ok_and(|s| s == StartupTaskState::Enabled || s == StartupTaskState::EnabledByPolicy);
        }
        use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
        unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, RRF_RT_REG_SZ, None, None, None) }.is_ok()
    }

    pub fn set_autostart(enable: bool) -> Result<()> {
        if is_packaged() {
            use windows::ApplicationModel::StartupTaskState;
            let task = startup_task()?;
            if !enable {
                task.Disable()?;
                return Ok(());
            }
            let state = task.RequestEnableAsync()?.join()?;
            if state == StartupTaskState::DisabledByUser {
                anyhow::bail!(
                    "{}",
                    crate::i18n::l(
                        "Başlangıç izni Görev Yöneticisi > Başlangıç uygulamaları'nda kapatılmış; oradan aç",
                        "Startup was turned off in Task Manager > Startup apps; turn it on there"
                    )
                );
            }
            return Ok(());
        }
        use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
        unsafe {
            if enable {
                let exe = std::env::current_exe()?;
                let command = wide(&format!("\"{}\" {}", exe.display(), super::TRAY_FLAG));
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    RUN_KEY,
                    RUN_VALUE,
                    REG_SZ.0,
                    Some(command.as_ptr().cast()),
                    (command.len() * 2) as u32,
                )
                .ok()?;
            } else {
                let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE);
            }
        }
        Ok(())
    }

    /// True when Windows started the app at sign-in: the Run key passes
    /// --tray, the MSIX StartupTask activates with kind StartupTask.
    pub fn started_by_autostart() -> bool {
        if std::env::args().any(|a| a == super::TRAY_FLAG) {
            return true;
        }
        if !is_packaged() {
            return false;
        }
        use windows::ApplicationModel::Activation::ActivationKind;
        windows::ApplicationModel::AppInstance::GetActivatedEventArgs()
            .and_then(|args| args.Kind())
            .is_ok_and(|kind| kind == ActivationKind::StartupTask)
    }
}

#[cfg(not(windows))]
mod other {
    use super::TrayEvent;

    pub fn start_tray(_tx: async_channel::Sender<TrayEvent>) {}
    pub fn stop_tray() {}
    pub fn notify(_title: &str, _body: &str) {}
    pub fn notify_info(_title: &str, _body: &str) {}
    pub fn hide_window(_hwnd: isize) {}
    pub fn show_window(_hwnd: isize) {}
    pub fn autostart_enabled() -> bool {
        false
    }
    pub fn from_store() -> bool {
        false
    }
    pub fn set_autostart(_enable: bool) -> anyhow::Result<()> {
        anyhow::bail!("not supported on this platform")
    }
    pub fn started_by_autostart() -> bool {
        false
    }
}
