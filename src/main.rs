// No console window next to the app (it is a GUI program).
#![windows_subsystem = "windows"]

#[macro_use]
mod i18n;
mod motion;
mod onboarding;
mod desktop;
mod extras;
mod oauth;
mod paths;
mod queue;
mod secrets;
mod status;
mod sync;
mod thumbs;
mod update;
mod upload;

use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants};
use gpui_kit::component::form::{Field, Form};
use gpui_kit::component::group_box::{GroupBox, GroupBoxVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::dialog::DialogEntrance;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::radio::RadioGroup;
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState, SliderValue};
use gpui_kit::component::select::{Select, SelectEvent, SelectItem, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{
    ActiveTheme, Disableable, Icon, IconName, Selectable, Sizable, Theme, ThemeMode, TitleBar, WindowExt, h_flex,
    v_flex,
};
use gpui_kit::*;
use gpui::prelude::FluentBuilder as _;
use queue::{Event, JobRecord, ProcessingEta, RateEstimator, Stage};
use status::Phase;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use sync::{AfterUpload, FileKey, SyncFolder};
use i18n::{Language, l};
use upload::{Controls, Privacy, VideoMeta};

const LOGO_PNG: &[u8] = include_bytes!("../assets/logo.png");

/// Lucide icons the bundled gpui-kit set does not include, served as `app-icons/<name>.svg`.
const APP_ICONS: &[(&str, &[u8])] = &[
    ("app-icons/film.svg", include_bytes!("../assets/icons/film.svg")),
    ("app-icons/type.svg", include_bytes!("../assets/icons/type.svg")),
    ("app-icons/text-align-start.svg", include_bytes!("../assets/icons/text-align-start.svg")),
    ("app-icons/eye.svg", include_bytes!("../assets/icons/eye.svg")),
    ("app-icons/list-video.svg", include_bytes!("../assets/icons/list-video.svg")),
    ("app-icons/shapes.svg", include_bytes!("../assets/icons/shapes.svg")),
    ("app-icons/tags.svg", include_bytes!("../assets/icons/tags.svg")),
    ("app-icons/baby.svg", include_bytes!("../assets/icons/baby.svg")),
    ("app-icons/calendar-clock.svg", include_bytes!("../assets/icons/calendar-clock.svg")),
    ("app-icons/image.svg", include_bytes!("../assets/icons/image.svg")),
    ("app-icons/captions.svg", include_bytes!("../assets/icons/captions.svg")),
    ("app-icons/folder.svg", include_bytes!("../assets/icons/folder.svg")),
    ("app-icons/text-cursor-input.svg", include_bytes!("../assets/icons/text-cursor-input.svg")),
    ("app-icons/trash.svg", include_bytes!("../assets/icons/trash.svg")),
    ("app-icons/files.svg", include_bytes!("../assets/icons/files.svg")),
    ("app-icons/languages.svg", include_bytes!("../assets/icons/languages.svg")),
    ("app-icons/sun-moon.svg", include_bytes!("../assets/icons/sun-moon.svg")),
    ("app-icons/circle-user.svg", include_bytes!("../assets/icons/circle-user.svg")),
    ("app-icons/hard-drive.svg", include_bytes!("../assets/icons/hard-drive.svg")),
    ("app-icons/key-round.svg", include_bytes!("../assets/icons/key-round.svg")),
    ("app-icons/layers.svg", include_bytes!("../assets/icons/layers.svg")),
    ("app-icons/folder-sync.svg", include_bytes!("../assets/icons/folder-sync.svg")),
    ("app-icons/app-window.svg", include_bytes!("../assets/icons/app-window.svg")),
    ("app-icons/power.svg", include_bytes!("../assets/icons/power.svg")),
    ("app-icons/bell.svg", include_bytes!("../assets/icons/bell.svg")),
    ("app-icons/gauge.svg", include_bytes!("../assets/icons/gauge.svg")),
    ("app-icons/github.svg", include_bytes!("../assets/icons/github.svg")),
    ("app-icons/circle-check.svg", include_bytes!("../assets/icons/circle-check.svg")),
    ("app-icons/circle-dashed.svg", include_bytes!("../assets/icons/circle-dashed.svg")),
    ("app-icons/info.svg", include_bytes!("../assets/icons/info.svg")),
    ("app-icons/heart.svg", include_bytes!("../assets/icons/heart.svg")),
    ("app-icons/refresh-cw.svg", include_bytes!("../assets/icons/refresh-cw.svg")),
    ("app-icons/download.svg", include_bytes!("../assets/icons/download.svg")),
    ("app-icons/rotate-ccw.svg", include_bytes!("../assets/icons/rotate-ccw.svg")),
    ("app-icons/external-link.svg", include_bytes!("../assets/icons/external-link.svg")),
    ("app-icons/sparkles.svg", include_bytes!("../assets/icons/sparkles.svg")),
    ("app-icons/star.svg", include_bytes!("../assets/icons/star.svg")),
    ("app-icons/scroll-text.svg", include_bytes!("../assets/icons/scroll-text.svg")),
];

/// gpui-kit's assets plus `APP_ICONS`.
struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> anyhow::Result<Option<std::borrow::Cow<'static, [u8]>>> {
        match APP_ICONS.iter().find(|(p, _)| *p == path) {
            Some((_, bytes)) => Ok(Some(std::borrow::Cow::Borrowed(*bytes))),
            None => assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        assets::Assets.list(path)
    }
}

fn app_icon(name: &str) -> Icon {
    Icon::empty().path(SharedString::from(format!("app-icons/{name}.svg")))
}

/// A form label with an icon in front, so each setting is recognisable at a glance.
fn field_label(icon: &'static str, text: &'static str) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    move |_, cx| {
        h_flex()
            .gap_2()
            .items_center()
            .child(app_icon(icon).small().text_color(cx.theme().muted_foreground))
            .child(text)
    }
}
/// How often speed and ETA text refresh.
const TICK: Duration = Duration::from_millis(500);
/// How often the folder scan timer wakes to see whether a scan is due.
const SCAN_CHECK: Duration = Duration::from_secs(1);
/// A new file must look the same in two scans in a row. While one waits, the
/// next scan comes after this at most, even with a long scan interval.
const CONFIRM_SCAN: Duration = Duration::from_secs(15);
/// The most uploads that may run at once.
const MAX_PARALLEL: usize = 20;

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Upload,
    Folders,
    Settings,
    About,
}

impl Panel {
    /// Position in the title bar, so a page slides in from the side its tab is on.
    fn order(self) -> i8 {
        match self {
            Panel::Upload => 0,
            Panel::Folders => 1,
            Panel::Settings => 2,
            Panel::About => 3,
        }
    }
}

const PRIVACY_OPTIONS: [Privacy; 3] = [Privacy::Private, Privacy::Unlisted, Privacy::Public];
/// Upload bandwidth limits offered in Settings, bytes per second (0 = none).
const RATE_OPTIONS: [u64; 5] = [0, 1_000_000, 2_000_000, 5_000_000, 10_000_000];

fn rate_label(rate: u64) -> String {
    if rate == 0 { l("Sınırsız", "Unlimited").into() } else { format!("{} MB/s", rate / 1_000_000) }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// One option in a Select: the stored value and the shown text.
#[derive(Clone)]
struct Choice {
    value: SharedString,
    title: SharedString,
}

impl SelectItem for Choice {
    type Value = SharedString;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &SharedString {
        &self.value
    }
}

type ChoiceSelect = Entity<SelectState<Vec<Choice>>>;

fn category_choices() -> Vec<Choice> {
    extras::CATEGORIES
        .iter()
        .map(|(id, tr, en)| Choice { value: (*id).into(), title: l(tr, en).into() })
        .collect()
}

/// "None" (empty value) first, then the channel's playlists.
fn playlist_choices(playlists: &[(String, String)]) -> Vec<Choice> {
    std::iter::once(Choice { value: "".into(), title: l("Yok", "None").into() })
        .chain(playlists.iter().map(|(id, title)| Choice { value: id.clone().into(), title: title.clone().into() }))
        .collect()
}

fn new_select(items: Vec<Choice>, value: &str, window: &mut Window, cx: &mut Context<UploaderApp>) -> ChoiceSelect {
    let value = SharedString::from(value.to_owned());
    cx.new(|cx| {
        let mut state = SelectState::new(items, None, window, cx);
        state.set_selected_value(&value, window, cx);
        state
    })
}

/// The selected value; None for nothing or the empty "None" choice.
fn selected(select: &ChoiceSelect, cx: &App) -> Option<String> {
    select.read(cx).selected_value().filter(|v| !v.is_empty()).map(|v| v.to_string())
}

/// Replaces a Select's items and keeps its value when it still exists.
fn reset_items(select: &ChoiceSelect, items: Vec<Choice>, window: &mut Window, cx: &mut App) {
    select.update(cx, |state, cx| {
        let value = state.selected_value().cloned().unwrap_or_default();
        state.set_items(items, window, cx);
        state.set_selected_value(&value, window, cx);
    });
}

fn text_input(placeholder: &str, value: &str, window: &mut Window, cx: &mut Context<UploaderApp>) -> Entity<InputState> {
    let value = value.to_owned();
    let placeholder = placeholder.to_owned();
    cx.new(|cx| {
        let mut state = InputState::new(window, cx).placeholder(placeholder);
        state.set_value(value, window, cx);
        state
    })
}

fn privacy_label(privacy: Privacy) -> &'static str {
    match privacy {
        Privacy::Private => l("Gizli", "Private"),
        Privacy::Unlisted => l("Liste dışı", "Unlisted"),
        Privacy::Public => l("Herkese açık", "Public"),
    }
}

/// A watched folder plus scan state that lives only in memory.
struct FolderState {
    cfg: SyncFolder,
    pending: HashMap<PathBuf, FileKey>,
    scanning: bool,
    last_scan: Option<Instant>,
    last_result: String,
}

impl FolderState {
    fn new(cfg: SyncFolder) -> Self {
        Self {
            cfg,
            pending: HashMap::new(),
            scanning: false,
            last_scan: None,
            last_result: String::new(),
        }
    }
}

/// A queue entry: the persisted record plus live, in-memory progress.
struct Job {
    rec: JobRecord,
    controls: Controls,
    /// Cancel = pause, then drop the job once the worker has stopped.
    cancel_requested: bool,
    rate: RateEstimator,
    processing_percent: Option<f32>,
    processing_eta: ProcessingEta,
    /// When the job last turned Done or Failed, for a short highlight.
    flashed_at: Option<Instant>,
}

impl Job {
    fn new(rec: JobRecord) -> Self {
        Self {
            rec,
            controls: Controls::default(),
            cancel_requested: false,
            rate: RateEstimator::default(),
            processing_percent: None,
            processing_eta: ProcessingEta::default(),
            flashed_at: None,
        }
    }

    fn sent(&self) -> u64 {
        self.controls.sent.load(Ordering::Relaxed)
    }

    fn progress(&self) -> f32 {
        match self.rec.stage {
            Stage::Uploading | Stage::Paused if self.rec.size > 0 => {
                self.sent() as f32 / self.rec.size as f32 * 100.0
            }
            Stage::Processing => self.processing_percent.unwrap_or(0.0),
            Stage::Done => 100.0,
            _ => 0.0,
        }
    }

    fn detail(&self, now: Instant) -> String {
        match self.rec.stage {
            Stage::Uploading if self.sent() > 0 || self.rate.rate() > 0.0 => {
                let sent = self.sent();
                let mut text = format!(
                    "{} / {}",
                    queue::format_mb(sent),
                    queue::format_mb(self.rec.size)
                );
                match self.rate.eta(self.rec.size.saturating_sub(sent)) {
                    Some(eta) => {
                        text += &t!(
                            " · {:.1} MB/s · {} kaldı",
                            " · {:.1} MB/s · {} left",
                            self.rate.rate() / 1e6,
                            queue::format_duration(eta)
                        )
                    }
                    None => text += l(" · hız ölçülüyor…", " · measuring speed…"),
                }
                text
            }
            Stage::Processing => {
                let mut text = String::from(l("YouTube işliyor", "YouTube is processing"));
                if let Some(p) = self.processing_percent {
                    text += &t!(" · %{p:.0}", " · {p:.0}%");
                }
                text += &match self.processing_eta.remaining(now) {
                    Some(d) if d.is_zero() => l(" · bitmek üzere", " · almost done").to_string(),
                    Some(d) => t!(" · {} kaldı", " · {} left", queue::format_duration(d)),
                    None => l(" · süre hesaplanıyor…", " · estimating time…").to_string(),
                };
                text
            }
            _ => self.rec.message.clone(),
        }
    }
}

fn stage_label(stage: Stage) -> &'static str {
    match stage {
        Stage::Queued => l("Sırada", "Queued"),
        Stage::Uploading => l("Yükleniyor", "Uploading"),
        Stage::Paused => l("Duraklatıldı", "Paused"),
        Stage::Processing => l("İşleniyor", "Processing"),
        Stage::Done => l("Tamamlandı", "Done"),
        Stage::Failed => l("Hata", "Error"),
    }
}

/// The data folder (`%APPDATA%\Uplech`) and the stored Google login.
#[derive(Clone)]
struct Storage {
    dir: PathBuf,
    tokens: oauth::TokenStore,
}

impl Storage {
    fn state_file(&self) -> PathBuf {
        self.dir.join(paths::STATE_FILE)
    }

    fn thumbnail_dir(&self) -> PathBuf {
        self.dir.join(paths::THUMBNAIL_DIR)
    }

    fn secret_file(&self) -> PathBuf {
        self.dir.join(paths::SECRET_FILE)
    }
}

fn worker_env(client: &oauth::ClientSource, storage: &Storage) -> queue::Env {
    queue::Env {
        client: client.clone(),
        tokens: storage.tokens.clone(),
        thumbnail_dir: storage.thumbnail_dir(),
    }
}

fn spawn_worker(client: &oauth::ClientSource, storage: &Storage, job: &Job, tx: &async_channel::Sender<(u64, Event)>) {
    let env = worker_env(client, storage);
    let (rec, controls, tx) = (job.rec.clone(), job.controls.clone(), tx.clone());
    // reqwest::blocking must not run on GPUI's executors: use a plain thread.
    std::thread::spawn(move || queue::run(env, rec, controls, tx));
}

struct UploaderApp {
    /// None until a client file is chosen; official builds have one built in.
    client: Option<oauth::ClientSource>,
    storage: Storage,
    pending: Vec<PathBuf>,
    title: Entity<InputState>,
    description: Entity<TextareaState>,
    privacy: Privacy,
    jobs: Vec<Job>,
    next_id: u64,
    max_parallel: usize,
    theme: queue::ThemeChoice,
    language: Language,
    logo: Arc<Image>,
    /// Error or validation text, shown in the danger color.
    notice: SharedString,
    /// Neutral status text (migration done, signed out).
    info: SharedString,
    tx: async_channel::Sender<(u64, Event)>,
    panel: Panel,
    folders: Vec<FolderState>,
    seen: HashSet<FileKey>,
    sync_paused: bool,
    next_folder_id: u64,
    /// Settings: what new uploads and new sync folders start with.
    default_privacy: Privacy,
    default_after: AfterUpload,
    /// "Add folder" form.
    new_folder: Option<PathBuf>,
    new_privacy: Privacy,
    new_after: AfterUpload,
    new_include_existing: bool,
    new_template: Entity<InputState>,
    new_playlist: ChoiceSelect,
    /// Upload form, "More details".
    show_details: bool,
    category: ChoiceSelect,
    tags: Entity<InputState>,
    made_for_kids: bool,
    playlist: ChoiceSelect,
    schedule_at: Entity<InputState>,
    custom_thumbnail: Option<PathBuf>,
    captions: Option<PathBuf>,
    caption_language: Entity<InputState>,
    /// Settings: what new videos (and every folder sync video) start with.
    video_defaults: queue::VideoDefaults,
    default_category: ChoiceSelect,
    default_tags: Entity<InputState>,
    playlists: Vec<(String, String)>,
    playlists_loading: bool,
    notifications: bool,
    close_to_tray: bool,
    /// The "still running in the tray" notice was shown this run.
    told_tray: bool,
    rate_limit: u64,
    autostart: bool,
    /// Main window handle, for hiding to the tray.
    hwnd: isize,
    /// Newest GitHub release, once a check found one newer than this build.
    update: Option<update::Release>,
    /// GitHub's releases, newest first. None until a check succeeds.
    releases: Option<Vec<update::Release>>,
    /// The first start after an update: show the notes once they are here.
    welcome_update: bool,
    /// An update check or download is running.
    update_busy: bool,
    skipped_version: Option<String>,
    last_seen_version: Option<String>,
    /// Seconds between folder scans.
    scan_secs: u64,
    /// When folders were last scanned by the timer.
    last_scan: Option<Instant>,
    parallel_slider: Entity<SliderState>,
    scan_slider: Entity<SliderState>,
    /// Animations off even when Windows allows them.
    reduce_motion: bool,
    /// The first-run welcome screens are done; until then they cover the app.
    onboarding_done: bool,
    star: queue::StarRequest,
    /// Which welcome screen is showing.
    onboarding_step: usize,
    /// The panel shown before the current one, to slide in from its side.
    prev_panel: Panel,
    /// The last welcome-screen move went forward.
    onboarding_forward: bool,
    /// The minute the About page's relative time was last drawn for.
    shown_minute: u64,
}

impl UploaderApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Files used to live in the folder the app ran from; copy them once.
        let old_dir = std::env::current_dir().unwrap_or_default();
        let storage = Storage {
            dir: paths::data_dir(),
            tokens: oauth::TokenStore {
                legacy_files: vec![
                    old_dir.join(paths::LEGACY_TOKEN_FILE),
                    paths::data_dir().join(paths::LEGACY_TOKEN_FILE),
                ],
            },
        };
        let mut migration = paths::migrate_from(&old_dir, &storage.dir);
        // Up to 0.3.0 the app was YtUploader. Its data, backup and login are
        // copied and never changed: it may still be installed and running.
        let mut old_app_dir: Option<PathBuf> = None;
        if !storage.state_file().exists() {
            for dir in paths::legacy_data_dirs() {
                match paths::migrate_from(&dir, &storage.dir) {
                    Ok(copied) if !copied.is_empty() => {
                        old_app_dir = Some(dir);
                        migration = Ok(copied);
                        break;
                    }
                    Err(e) => {
                        migration = Err(e);
                        break;
                    }
                    Ok(_) => {}
                }
            }
        }
        // A reinstall starts without state; bring the settings back from the backup.
        let restored = paths::restore_backup(&paths::backup_dir(), &storage.dir);
        let restored_old_backup = matches!(restored, Ok(false))
            && paths::restore_backup(&paths::legacy_backup_dir(), &storage.dir).unwrap_or(false);
        let from_old_app = old_app_dir.is_some() || restored_old_backup;
        let fresh_install = !storage.state_file().exists();
        let mut saved = queue::load(&storage.state_file());
        for job in &mut saved.jobs {
            job.thumbnail = job.thumbnail.take().map(|p| {
                let p = paths::rebase(&p, &storage.dir);
                match &old_app_dir {
                    Some(old) => paths::move_root(&p, old, &storage.dir),
                    None => p,
                }
            });
        }
        if from_old_app {
            // Only uploaded videos (finished or still processing) come along,
            // and folder sync starts off, so the two apps never upload the
            // same video while both are installed.
            saved.jobs.retain(queue::JobRecord::is_uploaded);
            saved.sync_paused = true;
            oauth::import_legacy_login();
        }
        i18n::set_language(saved.language);
        apply_reduce_motion(saved.reduce_motion, cx);
        let theme = saved.theme_choice();
        apply_theme(theme, window, cx);
        // With the System choice, follow Windows when its app mode changes.
        cx.observe_window_appearance(window, |this, window, cx| {
            if this.theme == queue::ThemeChoice::System {
                apply_theme(this.theme, window, cx);
            }
        })
        .detach();

        let title = cx.new(|cx| {
            InputState::new(window, cx).placeholder(Self::title_placeholder())
        });
        let description = cx.new(|cx| TextareaState::new(window, cx).placeholder(l("Açıklama", "Description")));

        let (tx, rx) = async_channel::unbounded::<(u64, Event)>();
        cx.spawn_in(window, async move |this, cx| {
            while let Ok((id, event)) = rx.recv().await {
                if this.update_in(cx, |this, window, cx| this.on_event(id, event, window, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                if this.update(cx, |this, cx| this.scan_if_due(cx)).is_err() {
                    break;
                }
                cx.background_executor().timer(SCAN_CHECK).await;
            }
        })
        .detach();

        let (notice, info): (SharedString, SharedString) = match &migration {
            _ if from_old_app => (
                "".into(),
                l(
                    "YtUploader verilerin Uplech'e kopyalandı. Aynı video iki kez yüklenmesin diye klasör senkronu kapalı; eski uygulamayı kaldırınca Ayarlar'dan aç.",
                    "Your YtUploader data was copied to Uplech. Folder sync is off so no video uploads twice; turn it on in Settings once the old app is removed.",
                )
                .into(),
            ),
            Ok(copied) if !copied.is_empty() => (
                "".into(),
                t!(
                    "Veriler {} klasörüne kopyalandı (eski dosyalar yerinde duruyor)",
                    "Data copied to {} (the old files are still in place)",
                    storage.dir.display()
                )
                .into(),
            ),
            Err(e) => (
                t!("Veriler yeni klasöre kopyalanamadı: {e}", "Could not copy data to the new folder: {e}").into(),
                "".into(),
            ),
            _ => match restored {
                Ok(true) => ("".into(), l("Önceki ayarların geri yüklendi.", "Your previous settings were restored.").into()),
                Err(e) => (t!("Ayar yedeği okunamadı: {e}", "Could not read the settings backup: {e}").into(), "".into()),
                Ok(false) => ("".into(), "".into()),
            },
        };
        let defaults = saved.video_defaults.clone();
        let category = new_select(category_choices(), &defaults.category_id, window, cx);
        let default_category = new_select(category_choices(), &defaults.category_id, window, cx);
        let playlist = new_select(playlist_choices(&saved.playlists), "", window, cx);
        let new_playlist = new_select(playlist_choices(&saved.playlists), "", window, cx);
        let tags_hint = l("virgülle ayır: oyun, cs2", "comma separated: gaming, cs2");
        let tags = text_input(tags_hint, &defaults.tags, window, cx);
        let default_tags = text_input(tags_hint, &defaults.tags, window, cx);
        let schedule_at = text_input("2027-01-15 18:00", "", window, cx);
        let caption_language = text_input("tr", if i18n::english() { "en" } else { "tr" }, window, cx);
        let new_template = text_input(sync::DEFAULT_TEMPLATE, sync::DEFAULT_TEMPLATE, window, cx);
        cx.subscribe_in(&default_category, window, |this, _, event: &SelectEvent<Vec<Choice>>, window, cx| {
            if let SelectEvent::Confirm(Some(value)) = event {
                this.video_defaults.category_id = value.to_string();
                let value = value.clone();
                this.category.update(cx, |s, cx| s.set_selected_value(&value, window, cx));
                this.persist();
            }
        })
        .detach();
        cx.subscribe_in(&default_tags, window, |this, state, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::Change) {
                let text = state.read(cx).value().to_string();
                this.video_defaults.tags = text.clone();
                this.tags.update(cx, |s, cx| s.set_value(text, window, cx));
                this.persist();
            }
        })
        .detach();
        upload::set_rate_limit(saved.rate_limit);
        let max_parallel = saved.max_parallel.clamp(1, MAX_PARALLEL);
        let scan_secs = sync::SCAN_STEPS[sync::scan_step_index(saved.scan_secs)];
        let parallel_slider = cx.new(|_| {
            SliderState::new().min(1.).max(MAX_PARALLEL as f32).step(1.).default_value(max_parallel as f32)
        });
        let scan_slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max((sync::SCAN_STEPS.len() - 1) as f32)
                .step(1.)
                .default_value(sync::scan_step_index(scan_secs) as f32)
        });
        cx.subscribe(&parallel_slider, |this, _, event: &SliderEvent, cx| {
            let (SliderEvent::Change(SliderValue::Single(v)) | SliderEvent::Release(SliderValue::Single(v))) = event else {
                return;
            };
            let n = (v.round() as usize).clamp(1, MAX_PARALLEL);
            if n != this.max_parallel {
                this.set_parallel(n, cx);
            }
        })
        .detach();
        cx.subscribe(&scan_slider, |this, _, event: &SliderEvent, cx| {
            let (SliderEvent::Change(SliderValue::Single(v)) | SliderEvent::Release(SliderValue::Single(v))) = event else {
                return;
            };
            let secs = sync::SCAN_STEPS[(v.round() as usize).min(sync::SCAN_STEPS.len() - 1)];
            if secs != this.scan_secs {
                this.scan_secs = secs;
                this.persist();
                cx.notify();
            }
        })
        .detach();

        // Tray icon: click shows the window, its menu can quit.
        let hwnd = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            match HasWindowHandle::window_handle(&*window).map(|h| h.as_raw()) {
                Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
                _ => 0,
            }
        };
        let (tray_tx, tray_rx) = async_channel::unbounded();
        desktop::start_tray(tray_tx);
        cx.spawn(async move |this, cx| {
            while let Ok(event) = tray_rx.recv().await {
                let alive = this.update(cx, |this, cx| match event {
                    desktop::TrayEvent::Show => desktop::show_window(this.hwnd),
                    desktop::TrayEvent::Quit => {
                        this.persist();
                        desktop::stop_tray();
                        cx.quit();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        let weak = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| weak.update(cx, |this, _| this.close_requested()).unwrap_or(true));
        if hwnd != 0 && desktop::started_by_autostart() {
            window.on_next_frame(move |_, _| desktop::hide_window(hwnd));
        }

        let secret_file = storage.secret_file();
        let mut this = Self {
            panel: Panel::Upload,
            next_folder_id: saved.folders.iter().map(|f| f.id + 1).max().unwrap_or(1),
            folders: saved.folders.into_iter().map(FolderState::new).collect(),
            seen: saved.seen.into_iter().collect(),
            sync_paused: saved.sync_paused,
            default_privacy: saved.default_privacy,
            default_after: saved.default_after,
            new_folder: None,
            new_privacy: saved.default_privacy,
            new_after: saved.default_after,
            new_include_existing: false,
            client: oauth::ClientSource::find(secret_file),
            storage,
            pending: Vec::new(),
            title,
            description,
            privacy: saved.default_privacy,
            next_id: saved.jobs.iter().map(|j| j.id + 1).max().unwrap_or(1),
            jobs: saved.jobs.into_iter().map(Job::new).collect(),
            max_parallel,
            theme,
            language: saved.language,
            logo: Arc::new(Image::from_bytes(ImageFormat::Png, LOGO_PNG.to_vec())),
            notice,
            info,
            tx,
            new_template,
            new_playlist,
            show_details: false,
            category,
            tags,
            made_for_kids: defaults.made_for_kids,
            playlist,
            schedule_at,
            custom_thumbnail: None,
            captions: None,
            caption_language,
            video_defaults: defaults,
            default_category,
            default_tags,
            playlists: saved.playlists,
            playlists_loading: false,
            notifications: saved.notifications,
            close_to_tray: saved.close_to_tray,
            told_tray: false,
            rate_limit: saved.rate_limit,
            autostart: desktop::autostart_enabled(),
            hwnd,
            update: None,
            releases: None,
            welcome_update: false,
            update_busy: false,
            skipped_version: saved.skipped_version,
            last_seen_version: saved.last_seen_version,
            scan_secs,
            last_scan: None,
            parallel_slider,
            scan_slider,
            reduce_motion: saved.reduce_motion,
            onboarding_done: saved.onboarding_done,
            star: saved.star,
            onboarding_step: 0,
            prev_panel: Panel::Upload,
            onboarding_forward: true,
            shown_minute: 0,
        };
        // After an update: show what changed, once GitHub has answered. Offline,
        // the next start tries again. A first install has nothing to compare.
        if this.last_seen_version.as_deref() != Some(update::CURRENT) {
            if fresh_install {
                this.last_seen_version = Some(update::CURRENT.to_string());
                this.persist();
            } else {
                this.welcome_update = true;
            }
        }
        // Quietly load the releases shortly after start; also finds a newer one.
        {
            this.update_busy = true;
            let tx = this.tx.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(2));
                let result = update::releases().map_err(|e| format!("{e:#}"));
                let _ = tx.send_blocking((0, Event::UpdateChecked { result, manual: false }));
            });
        }
        // Watching processing is read-only, so it restarts by itself.
        if let Some(client) = this.client.clone() {
            for job in this.jobs.iter().filter(|j| j.rec.stage == Stage::Processing) {
                spawn_worker(&client, &this.storage, job, &this.tx);
            }
            // Videos finished before thumbnails existed (or whose file was lost).
            for job in this.jobs.iter().filter(|j| {
                j.rec.stage == Stage::Done
                    && j.rec.video_id.as_deref().is_some_and(|id| !thumbs::is_youtube(j.rec.thumbnail.as_ref(), id))
            }) {
                if let Some(video_id) = job.rec.video_id.clone() {
                    let (env, id, tx) = (worker_env(&client, &this.storage), job.rec.id, this.tx.clone());
                    std::thread::spawn(move || queue::fetch_missing_thumbnail(env, id, video_id, tx));
                }
            }
        }
        this
    }

    fn persist(&mut self) {
        let saved = queue::Saved {
            dark: self.theme == queue::ThemeChoice::Dark,
            theme: Some(self.theme),
            max_parallel: self.max_parallel,
            jobs: self.jobs.iter().map(|j| j.rec.clone()).collect(),
            folders: self.folders.iter().map(|f| f.cfg.clone()).collect(),
            seen: self.seen.iter().cloned().collect(),
            sync_paused: self.sync_paused,
            default_privacy: self.default_privacy,
            default_after: self.default_after,
            language: self.language,
            video_defaults: self.video_defaults.clone(),
            playlists: self.playlists.clone(),
            notifications: self.notifications,
            close_to_tray: self.close_to_tray,
            rate_limit: self.rate_limit,
            last_seen_version: self.last_seen_version.clone(),
            skipped_version: self.skipped_version.clone(),
            scan_secs: self.scan_secs,
            reduce_motion: self.reduce_motion,
            onboarding_done: self.onboarding_done,
            star: self.star.clone(),
        };
        if let Err(e) = queue::save(&self.storage.state_file(), &saved) {
            self.notice = t!("Kuyruk kaydedilemedi: {e:#}", "Could not save the queue: {e:#}").into();
        }
        // Settings backup outside the package folder, so an uninstall keeps it.
        // Of the queue only uploaded videos go in: unfinished uploads hold
        // upload session links, which stay out of it.
        let backup = paths::backup_dir();
        let jobs = saved.jobs.iter().filter(|j| j.is_uploaded()).cloned().collect();
        let prefs = queue::Saved { jobs, ..saved };
        let _ = std::fs::create_dir_all(&backup).and_then(|_| {
            queue::save(&backup.join(paths::BACKUP_FILE), &prefs).map_err(std::io::Error::other)?;
            match self.client.as_ref().and_then(|c| c.file()) {
                Some(secret) if !backup.join(paths::SECRET_FILE).exists() => {
                    std::fs::copy(secret, backup.join(paths::SECRET_FILE)).map(|_| ())
                }
                _ => Ok(()),
            }
        });
    }

    /// Starts queued jobs while upload slots are free. Processing does not use a slot.
    fn schedule(&mut self) {
        let Some(client) = self.client.clone() else {
            if self.jobs.iter().any(|j| j.rec.stage == Stage::Queued) {
                self.notice = l("Yüklemeye başlamak için client_secret.json seç", "Choose client_secret.json in Settings to start uploading").into();
            }
            self.persist();
            return;
        };
        let mut active = self.jobs.iter().filter(|j| j.rec.stage == Stage::Uploading).count();
        for job in self.jobs.iter_mut().filter(|j| j.rec.stage == Stage::Queued) {
            if active >= self.max_parallel {
                break;
            }
            job.rec.stage = Stage::Uploading;
            job.rec.message = l("Başlıyor…", "Starting…").into();
            job.controls.pause.store(false, Ordering::Relaxed);
            job.rate.reset();
            spawn_worker(&client, &self.storage, job, &self.tx);
            active += 1;
        }
        self.persist();
    }

    fn on_event(&mut self, id: u64, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        let event = match event {
            Event::Playlists(result) => {
                self.on_playlists(result, window, cx);
                return;
            }
            Event::UpdateChecked { result, manual } => {
                self.on_update_checked(result, manual, window, cx);
                // The automatic check comes shortly after start: a calm moment.
                if !manual {
                    self.maybe_ask_for_star(window, cx);
                }
                return;
            }
            Event::UpdateDownloaded(result) => {
                self.update_busy = false;
                match result {
                    Ok(path) => {
                        self.info = l("Güncelleme indirildi, yükleyici açılıyor…", "Update downloaded, opening the installer…").into();
                        if let Err(e) = std::process::Command::new("explorer").arg(&path).spawn() {
                            self.notice = t!("Yükleyici açılamadı: {e}", "Could not open the installer: {e}").into();
                        }
                    }
                    Err(e) => self.notice = t!("Güncelleme indirilemedi: {e}", "Could not download the update: {e}").into(),
                }
                cx.notify();
                return;
            }
            Event::RevokeFailed(e) => {
                self.info = "".into();
                self.notice = t!(
                    "Bu bilgisayardaki giriş silindi ama Google'daki izin geri alınamadı: {e}. Hakkında > Google izinleri'nden kaldırabilirsin.",
                    "The sign-in was removed from this computer, but Google's permission could not be withdrawn: {e}. You can remove it from About > Google permissions."
                )
                .into();
                cx.notify();
                return;
            }
            event => event,
        };
        let notifications = self.notifications;
        let Some(job) = self.jobs.iter_mut().find(|j| j.rec.id == id) else {
            return;
        };
        let mut persist = true;
        let mut reschedule = false;
        let mut remove = false;
        let stage_before = job.rec.stage;
        match event {
            Event::Note(note) => {
                job.rec.message = note;
                persist = false;
            }
            Event::SessionStarted(url) => job.rec.session_url = Some(url),
            Event::Uploaded(video_id) => {
                job.rec.video_id = Some(video_id);
                job.rec.session_url = None;
                job.rec.stage = Stage::Processing;
                job.rec.message = l("Yüklendi. YouTube işliyor…", "Uploaded. YouTube is processing…").into();
                reschedule = true;
            }
            Event::Processing(Phase::Processing { percent, time_left_secs }) => {
                job.processing_percent = percent.or(job.processing_percent);
                job.processing_eta.update(Instant::now(), percent, time_left_secs);
                persist = false;
            }
            Event::Processing(Phase::Succeeded) => {
                job.rec.stage = Stage::Done;
                job.rec.message = l("İşleme tamamlandı, video izlenebilir", "Processing finished, the video is ready").into();
                if notifications {
                    desktop::notify(l("Video hazır", "Video ready"), &job.rec.meta.title);
                }
            }
            Event::Processing(Phase::Failed(reason)) => {
                job.rec.stage = Stage::Failed;
                if notifications {
                    desktop::notify(l("YouTube videoyu işleyemedi", "YouTube could not process the video"), &job.rec.meta.title);
                }
                job.rec.message = reason;
            }
            Event::Extras(note) => {
                job.rec.extras_done = true;
                job.rec.extras_note = Some(note);
            }
            Event::Playlists(_) | Event::UpdateChecked { .. } | Event::UpdateDownloaded(_) | Event::RevokeFailed(_) => unreachable!("handled above"),
            Event::Paused if job.cancel_requested => {
                // The worker has stopped; the YouTube session is abandoned
                // and expires on its own.
                remove = true;
                reschedule = true;
            }
            Event::Paused => {
                job.rec.stage = Stage::Paused;
                job.rec.message = l("Duraklatıldı", "Paused").into();
                reschedule = true;
            }
            Event::Thumbnail(path) => {
                // YouTube's thumbnail replaces the local one; a late local one
                // never replaces YouTube's.
                let is_local = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("local-"));
                match &job.rec.thumbnail {
                    Some(old) if is_local && old.exists() => {
                        let _ = std::fs::remove_file(&path);
                    }
                    old => {
                        if let Some(old) = old.as_ref().filter(|old| **old != path) {
                            let _ = std::fs::remove_file(old);
                        }
                        job.rec.thumbnail = Some(path);
                    }
                }
            }
            Event::FileAction(note) => {
                job.rec.message = format!("{} · {note}", job.rec.message);
            }
            Event::StoppedWatching(reason) => {
                job.rec.stage = Stage::Done;
                job.rec.message = reason;
            }
            Event::Failed(err) => {
                job.rec.stage = Stage::Failed;
                if notifications {
                    desktop::notify(l("Yükleme başarısız", "Upload failed"), &job.rec.meta.title);
                }
                job.rec.message = err;
                reschedule = true;
            }
        }
        if job.rec.stage != stage_before && matches!(job.rec.stage, Stage::Done | Stage::Failed) {
            job.flashed_at = Some(Instant::now());
        }
        if remove {
            self.forget_job(|j| j.rec.id != id);
        }
        if reschedule {
            self.schedule();
        } else if persist {
            self.persist();
        }
        cx.notify();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let mut active = false;
        for job in &mut self.jobs {
            match job.rec.stage {
                Stage::Uploading => {
                    let sent = job.sent();
                    job.rate.sample(now, sent);
                    active = true;
                }
                Stage::Processing => active = true,
                _ => {}
            }
        }
        // The About page's "1 minute ago" moves on by itself.
        let minute = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 60);
        if self.panel == Panel::About && minute != self.shown_minute {
            self.shown_minute = minute;
            active = true;
        }
        if active {
            cx.notify();
        }
    }

    fn pick_paths(
        &mut self,
        prompt: &'static str,
        multiple: bool,
        directories: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
        apply: impl FnOnce(&mut Self, Vec<PathBuf>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: !directories,
            directories,
            multiple,
            prompt: Some(prompt.into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            if paths.is_empty() {
                return;
            }
            this.update_in(cx, |this, window, cx| {
                apply(this, paths, window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn pick_videos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_paths(l("Videoları seç", "Choose videos"), true, false, window, cx, |this, paths, _, _| {
            this.pending = paths;
        });
    }

    fn pick_secret(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_paths(l("client_secret.json seç", "Choose client_secret.json"), false, false, window, cx, |this, mut paths, _, _| {
            let Some(chosen) = paths.pop() else { return };
            // Keep a copy in the data folder, so moving or deleting the
            // downloaded file does not break uploads.
            let target = this.storage.secret_file();
            let copied = std::fs::create_dir_all(&this.storage.dir)
                .and_then(|_| if chosen == target { Ok(0) } else { std::fs::copy(&chosen, &target) });
            match copied.map_err(anyhow::Error::from).and_then(|_| oauth::load_client_secret(&target).map(|_| ())) {
                Ok(()) => {
                    this.client = Some(oauth::ClientSource::File(target));
                    this.notice = "".into();
                    this.schedule();
                }
                Err(e) => this.notice = format!("{e:#}").into(),
            }
        });
    }

    fn sign_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.storage.tokens.clear() {
            Ok(token) => {
                // Withdraw the permission at Google too, not only the local copy.
                if let Some(token) = token {
                    let tx = self.tx.clone();
                    std::thread::spawn(move || {
                        if let Err(e) = oauth::revoke(&token) {
                            let _ = tx.send_blocking((0, Event::RevokeFailed(format!("{:#}", e))));
                        }
                    });
                }
                // Read from the account, so it goes with the sign-in.
                self.playlists.clear();
                self.rebuild_selects(window, cx);
                self.persist();
                self.info = l(
                    "Google oturumu kapatıldı. Sonraki yüklemede yeniden giriş istenir.",
                    "Signed out of Google. The next upload asks you to sign in again.",
                )
                .into()
            }
            Err(e) => self.notice = t!("Oturum kapatılamadı: {e:#}", "Could not sign out: {e:#}").into(),
        }
        cx.notify();
    }

    fn enqueue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending.is_empty() {
            self.notice = l("Önce video seç", "Choose a video first").into();
            cx.notify();
            return;
        }
        let publish_at = match extras::parse_schedule(&self.schedule_at.read(cx).value(), now_unix()) {
            Ok(at) => at,
            Err(e) => {
                self.notice = format!("{e:#}").into();
                self.show_details = true;
                cx.notify();
                return;
            }
        };
        let base = self.form_meta(publish_at, cx);
        let files = std::mem::take(&mut self.pending);
        let typed_title = self.title.read(cx).value().trim().to_string();
        let use_typed = files.len() == 1 && !typed_title.is_empty();
        self.notice = "".into();
        self.info = "".into();
        for path in files {
            let title = if use_typed {
                typed_title.clone()
            } else {
                path.file_stem().map_or_else(|| "Video".into(), |s| s.to_string_lossy().into_owned())
            };
            let meta = VideoMeta { title: extras::clean_title(&title), ..base.clone() };
            match JobRecord::new(self.next_id, path, meta) {
                Ok(rec) => self.push_job(rec),
                Err(e) => self.notice = format!("{e:#}").into(),
            }
            self.next_id += 1;
        }
        self.title.update(cx, |s, cx| s.set_value("", window, cx));
        self.description.update(cx, |s, cx| s.set_value("", window, cx));
        self.schedule_at.update(cx, |s, cx| s.set_value("", window, cx));
        self.custom_thumbnail = None;
        self.captions = None;
        self.schedule();
        cx.notify();
    }

    /// Everything the upload form sets except the title.
    fn form_meta(&self, publish_at: Option<String>, cx: &App) -> VideoMeta {
        VideoMeta {
            title: String::new(),
            description: self.description.read(cx).value().to_string(),
            privacy: self.privacy,
            category_id: selected(&self.category, cx).unwrap_or_else(|| extras::DEFAULT_CATEGORY.into()),
            tags: extras::parse_tags(&self.tags.read(cx).value()),
            made_for_kids: self.made_for_kids,
            publish_at,
            playlist_id: selected(&self.playlist, cx),
            thumbnail: self.custom_thumbnail.clone(),
            captions: self.captions.clone(),
            caption_language: self.caption_language.read(cx).value().trim().to_string(),
        }
    }

    fn pick_thumbnail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_paths(l("Küçük resim seç (JPG veya PNG)", "Choose a thumbnail (JPG or PNG)"), false, false, window, cx, |this, mut paths, _, _| {
            let Some(path) = paths.pop() else { return };
            let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).unwrap_or_default();
            let size = std::fs::metadata(&path).map_or(0, |m| m.len());
            if !matches!(ext.as_str(), "jpg" | "jpeg" | "png") {
                this.notice = l("Küçük resim JPG ya da PNG olmalı", "The thumbnail must be a JPG or PNG").into();
            } else if size > 2 * 1024 * 1024 {
                this.notice = l("Küçük resim en çok 2 MB olabilir", "The thumbnail can be at most 2 MB").into();
            } else {
                this.notice = "".into();
                this.custom_thumbnail = Some(path);
            }
        });
    }

    fn pick_captions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_paths(l("Altyazı dosyası seç (SRT, VTT)", "Choose a caption file (SRT, VTT)"), false, false, window, cx, |this, mut paths, _, _| {
            this.captions = paths.pop();
        });
    }

    fn load_playlists(&mut self, cx: &mut Context<Self>) {
        let Some(client) = self.client.clone() else {
            self.notice = l("Önce Ayarlar'dan client_secret.json seç", "Choose client_secret.json in Settings first").into();
            cx.notify();
            return;
        };
        if self.playlists_loading {
            return;
        }
        self.playlists_loading = true;
        let (tokens, tx) = (self.storage.tokens.clone(), self.tx.clone());
        // May open the browser for a Google sign-in, so it runs off the UI thread.
        std::thread::spawn(move || {
            let result = client.load()
                .and_then(|secret| oauth::get_access_token(&secret, &tokens))
                .and_then(|token| extras::list_playlists(&token))
                .map_err(|e| format!("{e:#}"));
            let _ = tx.send_blocking((0, Event::Playlists(result)));
        });
        cx.notify();
    }

    fn on_playlists(&mut self, result: Result<Vec<(String, String)>, String>, window: &mut Window, cx: &mut Context<Self>) {
        self.playlists_loading = false;
        match result {
            Ok(list) => {
                self.info = t!("{} oynatma listesi bulundu", "Found {} playlist(s)", list.len()).into();
                self.notice = "".into();
                self.playlists = list;
                self.rebuild_selects(window, cx);
                self.persist();
            }
            Err(e) => self.notice = e.into(),
        }
        cx.notify();
    }

    /// New playlists or a new language: refill every Select, keeping choices.
    fn rebuild_selects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for select in [&self.category, &self.default_category] {
            reset_items(select, category_choices(), window, cx);
        }
        for select in [&self.playlist, &self.new_playlist] {
            reset_items(select, playlist_choices(&self.playlists), window, cx);
        }
    }

    /// Drag and drop: videos go to the upload form, a folder to "Add folder".
    fn on_drop(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let videos: Vec<PathBuf> = paths.iter().filter(|p| p.is_file() && sync::is_video(p)).cloned().collect();
        let folder = paths.iter().find(|p| p.is_dir()).cloned();
        self.notice = "".into();
        self.info = "".into();
        if !videos.is_empty() {
            for video in videos {
                if !self.pending.contains(&video) {
                    self.pending.push(video);
                }
            }
            self.show_panel(Panel::Upload, cx);
        } else if let Some(folder) = folder {
            self.new_folder = Some(folder);
            self.show_panel(Panel::Folders, cx);
        } else {
            self.notice = l("Bırakılan dosyalar arasında video yok", "None of the dropped files is a video").into();
        }
        cx.notify();
    }

    /// The window's close button. With "close to tray" the app keeps running.
    fn close_requested(&mut self) -> bool {
        if self.close_to_tray && self.hwnd != 0 {
            desktop::hide_window(self.hwnd);
            if !self.told_tray {
                self.told_tray = true;
                desktop::notify_info(
                    l("Uplech çalışıyor", "Uplech is still running"),
                    l("Yüklemeler ve klasör senkronu sürüyor. Tepsi simgesinden açabilir ya da çıkabilirsin.", "Uploads and folder sync continue. Use the tray icon to open or quit."),
                );
            }
            return false;
        }
        self.persist();
        desktop::stop_tray();
        true
    }

    fn set_autostart(&mut self, on: bool, cx: &mut Context<Self>) {
        match desktop::set_autostart(on) {
            Ok(()) => self.autostart = desktop::autostart_enabled(),
            Err(e) => self.notice = t!("Başlangıç ayarlanamadı: {e:#}", "Could not change startup: {e:#}").into(),
        }
        cx.notify();
    }

    fn set_rate_limit(&mut self, rate: u64, cx: &mut Context<Self>) {
        self.rate_limit = rate;
        upload::set_rate_limit(rate);
        self.persist();
        cx.notify();
    }

    /// Adds a job and, off the UI thread, its Explorer thumbnail.
    fn push_job(&mut self, rec: JobRecord) {
        let (id, video, tx) = (rec.id, rec.path.clone(), self.tx.clone());
        let thumb_dir = self.storage.thumbnail_dir();
        std::thread::spawn(move || {
            let out = thumbs::local_path(&thumb_dir, id);
            if thumbs::make_local(&video, &out).is_ok() {
                let _ = tx.send_blocking((id, Event::Thumbnail(out)));
            }
        });
        self.jobs.push(Job::new(rec));
    }

    fn job_mut(&mut self, id: u64) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|j| j.rec.id == id)
    }

    /// Uploading: stop the worker (it reports Paused). Queued: just hold it back.
    fn pause_job(job: &mut Job) {
        match job.rec.stage {
            Stage::Uploading => {
                job.controls.pause.store(true, Ordering::Relaxed);
                job.rec.message = l("Duraklatılıyor…", "Pausing…").into();
            }
            Stage::Queued => {
                job.rec.stage = Stage::Paused;
                job.rec.message = l("Duraklatıldı", "Paused").into();
            }
            _ => {}
        }
    }

    fn pause(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(job) = self.job_mut(id) {
            Self::pause_job(job);
        }
        self.persist();
        cx.notify();
    }

    fn pause_all(&mut self, cx: &mut Context<Self>) {
        for job in &mut self.jobs {
            Self::pause_job(job);
        }
        self.persist();
        cx.notify();
    }

    /// Drops a job that has not finished uploading. A running upload is
    /// stopped first and removed when its worker reports back. A sync file
    /// stays "seen", so the folder scan will not queue it again.
    fn cancel(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(job) = self.job_mut(id) else { return };
        if job.rec.stage == Stage::Uploading {
            job.cancel_requested = true;
            job.controls.pause.store(true, Ordering::Relaxed);
            job.rec.message = l("İptal ediliyor…", "Cancelling…").into();
        } else {
            self.forget_job(|j| j.rec.id != id);
            self.schedule();
        }
        cx.notify();
    }

    /// Starts a background scan of every enabled folder not already scanning.
    /// `force` scans even while sync is paused or the folder is disabled.
    /// Scans on the timer: every `scan_secs`, sooner while a new file waits
    /// for its confirming second look.
    fn scan_if_due(&mut self, cx: &mut Context<Self>) {
        let mut every = Duration::from_secs(self.scan_secs);
        if self.folders.iter().any(|f| !f.pending.is_empty()) {
            every = every.min(CONFIRM_SCAN);
        }
        if self.last_scan.is_some_and(|t| t.elapsed() < every) {
            return;
        }
        self.last_scan = Some(Instant::now());
        self.scan_folders(false, cx);
    }

    fn scan_folders(&mut self, force: bool, cx: &mut Context<Self>) {
        if self.sync_paused && !force {
            return;
        }
        for folder in &mut self.folders {
            if folder.scanning || (!folder.cfg.enabled && !force) {
                continue;
            }
            folder.scanning = true;
            let (folder_id, dir) = (folder.cfg.id, folder.cfg.path.clone());
            let scan = cx.background_executor().spawn(async move { sync::scan(&dir) });
            cx.spawn(async move |this, cx| {
                let result = scan.await;
                this.update(cx, |this, cx| this.on_scan(folder_id, result, cx)).ok();
            })
            .detach();
        }
    }

    fn on_scan(&mut self, folder_id: u64, result: anyhow::Result<Vec<sync::Found>>, cx: &mut Context<Self>) {
        let Some(folder) = self.folders.iter_mut().find(|f| f.cfg.id == folder_id) else {
            return; // removed while scanning
        };
        folder.scanning = false;
        folder.last_scan = Some(Instant::now());
        let found = match result {
            Ok(found) => found,
            Err(e) => {
                folder.last_result = t!("Hata: {e:#}", "Error: {e:#}");
                cx.notify();
                return;
            }
        };

        if folder.cfg.baseline_pending {
            // "Only new videos": remember what is there now and upload nothing.
            let count = found.len();
            self.seen.extend(found.into_iter().map(|f| f.key));
            folder.cfg.baseline_pending = false;
            folder.last_result = t!(
                "{count} mevcut video atlandı; bundan sonra eklenenler yüklenecek",
                "Skipped {count} existing videos; new ones will be uploaded"
            );
            self.persist();
            cx.notify();
            return;
        }

        let ready = sync::ready(found, &self.seen, &mut folder.pending);
        let waiting = folder.pending.len();
        let (privacy, after) = (folder.cfg.privacy, folder.cfg.after);
        let (template, folder_playlist) = (folder.cfg.title_template.clone(), folder.cfg.playlist_id.clone());
        let defaults = self.video_defaults.clone();
        let mut added = 0;
        for key in ready {
            self.seen.insert(key.clone());
            // A file already in the queue under this path (e.g. modified after
            // queuing) is not queued twice.
            let busy = self.jobs.iter().any(|j| {
                j.rec.path == key.path && !matches!(j.rec.stage, Stage::Done | Stage::Failed)
            });
            if busy {
                continue;
            }
            let meta = VideoMeta {
                title: sync::render_title(&template, &key.path, key.modified),
                privacy,
                category_id: defaults.category_id.clone(),
                tags: extras::parse_tags(&defaults.tags),
                made_for_kids: defaults.made_for_kids,
                playlist_id: folder_playlist.clone(),
                ..VideoMeta::default()
            };
            self.push_job(JobRecord::from_key(self.next_id, &key, meta, after));
            self.next_id += 1;
            added += 1;
        }
        if let Some(folder) = self.folders.iter_mut().find(|f| f.cfg.id == folder_id) {
            folder.last_result = match (added, waiting) {
                (0, 0) => l("Yeni video yok", "No new videos").into(),
                (0, w) => t!("{w} dosya yazılmayı bitirmesi için bekleniyor", "Waiting for {w} file(s) to finish writing"),
                (a, 0) => t!("{a} yeni video kuyruğa eklendi", "Queued {a} new video(s)"),
                (a, w) => t!("{a} yeni video eklendi, {w} dosya bekleniyor", "Queued {a} new video(s), waiting for {w} file(s)"),
            };
        }
        if added > 0 {
            self.schedule();
        }
        cx.notify();
    }

    fn pick_new_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pick_paths(l("İzlenecek klasörü seç", "Choose a folder to watch"), false, true, window, cx, |this, mut paths, _, _| {
            this.new_folder = paths.pop();
        });
    }

    fn add_folder(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.new_folder.take() else {
            self.notice = l("Önce klasör seç", "Choose a folder first").into();
            cx.notify();
            return;
        };
        if self.folders.iter().any(|f| f.cfg.path == path) {
            self.notice = l("Bu klasör zaten izleniyor", "This folder is already being watched").into();
            cx.notify();
            return;
        }
        self.notice = "".into();
        self.info = "".into();
        self.folders.push(FolderState::new(SyncFolder {
            id: self.next_folder_id,
            path,
            privacy: self.new_privacy,
            after: self.new_after,
            enabled: true,
            baseline_pending: !self.new_include_existing,
            title_template: self.new_template.read(cx).value().trim().to_string(),
            playlist_id: selected(&self.new_playlist, cx),
        }));
        self.next_folder_id += 1;
        self.new_privacy = self.default_privacy;
        self.new_after = self.default_after;
        self.new_include_existing = false;
        self.persist();
        self.scan_folders(true, cx);
        cx.notify();
    }

    fn toggle_folder(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(folder) = self.folders.iter_mut().find(|f| f.cfg.id == id) {
            folder.cfg.enabled = !folder.cfg.enabled;
            folder.pending.clear();
        }
        self.persist();
        cx.notify();
    }

    fn remove_folder(&mut self, id: u64, cx: &mut Context<Self>) {
        self.folders.retain(|f| f.cfg.id != id);
        self.persist();
        cx.notify();
    }

    fn set_sync_paused(&mut self, paused: bool, cx: &mut Context<Self>) {
        self.sync_paused = paused;
        for folder in &mut self.folders {
            folder.pending.clear();
        }
        self.persist();
        if !paused {
            self.scan_folders(false, cx);
        }
        cx.notify();
    }

    /// Paused or failed uploads go back to the queue; the worker resumes the session.
    fn requeue(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(job) = self.job_mut(id) {
            job.rec.stage = Stage::Queued;
            job.rec.message = l("Sırada", "Queued").into();
        }
        self.schedule();
        cx.notify();
    }

    fn resume_all(&mut self, cx: &mut Context<Self>) {
        for job in self.jobs.iter_mut().filter(|j| j.rec.stage == Stage::Paused) {
            job.rec.stage = Stage::Queued;
            job.rec.message = l("Sırada", "Queued").into();
        }
        self.schedule();
        cx.notify();
    }

    /// Drops the job and its cached thumbnail.
    fn forget_job(&mut self, keep: impl Fn(&Job) -> bool) {
        for job in self.jobs.iter().filter(|j| !keep(j)) {
            if let Some(path) = &job.rec.thumbnail {
                let _ = std::fs::remove_file(path);
            }
        }
        self.jobs.retain(keep);
    }

    fn remove(&mut self, id: u64, cx: &mut Context<Self>) {
        self.forget_job(|j| j.rec.id != id);
        self.persist();
        cx.notify();
    }

    fn clear_finished(&mut self, cx: &mut Context<Self>) {
        self.forget_job(|j| j.rec.stage != Stage::Done);
        self.persist();
        cx.notify();
    }

    fn set_theme(&mut self, theme: queue::ThemeChoice, window: &mut Window, cx: &mut Context<Self>) {
        self.theme = theme;
        apply_theme(theme, window, cx);
        window.refresh();
        self.persist();
    }

    fn set_language(&mut self, language: Language, window: &mut Window, cx: &mut Context<Self>) {
        self.language = language;
        i18n::set_language(language);
        self.title.update(cx, |s, cx| s.set_placeholder(Self::title_placeholder(), window, cx));
        self.description
            .update(cx, |s, cx| s.set_placeholder(l("Açıklama", "Description"), window, cx));
        let tags_hint = l("virgülle ayır: oyun, cs2", "comma separated: gaming, cs2");
        for input in [&self.tags, &self.default_tags] {
            input.update(cx, |s, cx| s.set_placeholder(tags_hint, window, cx));
        }
        self.rebuild_selects(window, cx);
        self.persist();
        cx.notify();
    }

    fn title_placeholder() -> &'static str {
        l(
            "Başlık (birden çok dosyada dosya adları kullanılır)",
            "Title (file names are used for multiple files)",
        )
    }

    fn set_reduce_motion(&mut self, on: bool, cx: &mut Context<Self>) {
        self.reduce_motion = on;
        apply_reduce_motion(on, cx);
        self.persist();
        cx.notify();
    }

    fn show_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        if panel != self.panel {
            self.prev_panel = self.panel;
            self.panel = panel;
        }
        cx.notify();
    }

    fn set_parallel(&mut self, n: usize, cx: &mut Context<Self>) {
        self.max_parallel = n;
        self.schedule();
        cx.notify();
    }

}

/// "Reduce animations" on forces still UI; off follows Windows' setting.
fn apply_reduce_motion(on: bool, cx: &mut App) {
    use gpui_kit::base::{ReduceMotionPreference, set_reduce_motion_preference};
    let preference = if on { ReduceMotionPreference::Reduce } else { ReduceMotionPreference::System };
    set_reduce_motion_preference(preference, cx);
}

/// The body of the update and changelog dialogs: a muted line, then the
/// notes, which rise in a moment after the dialog itself.
fn dialog_body(id: &'static str, subtitle: Option<Div>, notes: TextView, max_h: Pixels, cx: &App) -> Div {
    let notes = div()
        .id(SharedString::from(format!("{id}-notes")))
        .max_h(max_h)
        .overflow_y_scroll()
        .child(notes);
    v_flex()
        .gap_3()
        .children(subtitle.map(|line| motion::enter(line, SharedString::from(format!("{id}-sub-in")), 420, 0.15, 0., 6., cx)))
        .child(motion::enter(notes, SharedString::from(format!("{id}-notes-in")), 560, 0.3, 0., 14., cx))
}

fn notes_or_placeholder(release: &update::Release) -> String {
    match release.notes() {
        "" => l("Bu sürüm için not yazılmamış.", "This release has no notes.").to_owned(),
        notes => notes.to_owned(),
    }
}

/// When this build of the app was put on the machine, from its exe's time.
fn installed_at() -> Option<u64> {
    let modified = std::env::current_exe().ok()?.metadata().ok()?.modified().ok()?;
    modified.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// Privacy policy, YouTube's terms and Google's page for withdrawing access:
/// YouTube's API policies ask every client to show these.
fn legal_links(id: &'static str, cx: &App) -> Div {
    let link = |name: &str, label: &'static str, url: &'static str| {
        div()
            .id(SharedString::from(format!("{id}-{name}")))
            .cursor_pointer()
            .text_color(cx.theme().primary)
            .hover(|s| s.underline())
            .child(label)
            .on_click(move |_, _, cx| cx.open_url(url))
    };
    h_flex()
        .w_full()
        .flex_wrap()
        .justify_center()
        .gap_4()
        .pt_2()
        .text_xs()
        .child(link("privacy", l("Gizlilik politikası", "Privacy policy"), l(update::PRIVACY_URL_TR, update::PRIVACY_URL_EN)))
        .child(link("terms", l("YouTube Hizmet Şartları", "YouTube Terms of Service"), "https://www.youtube.com/t/terms"))
        .child(link("permissions", l("Google izinleri", "Google permissions"), "https://security.google.com/settings/security/permissions"))
}

/// A slider with its current value shown at the end.
fn slider_row(slider: Slider, value: String, cx: &App) -> impl IntoElement {
    h_flex()
        .gap_4()
        .items_center()
        .w_full()
        .max_w(px(420.))
        .child(div().flex_1().child(slider))
        .child(
            div()
                .min_w(px(64.))
                .text_right()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().primary)
                .child(value),
        )
}

/// Light or dark from the choice; System reads Windows' app mode.
fn apply_theme(theme: queue::ThemeChoice, window: &mut Window, cx: &mut App) {
    match theme {
        queue::ThemeChoice::System => Theme::sync_system_appearance(Some(window), cx),
        queue::ThemeChoice::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        queue::ThemeChoice::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// A neutral chip in the theme's foreground color, so the label keeps full
/// contrast in both themes; Done and Failed add a colored icon instead of
/// tinting the text.
fn stage_tag(stage: Stage, cx: &App) -> Tag {
    let theme = cx.theme();
    let icon = match stage {
        Stage::Done => Some(Icon::new(IconName::CircleCheck).text_color(theme.success)),
        Stage::Failed => Some(Icon::new(IconName::CircleX).text_color(theme.danger)),
        _ => None,
    };
    Tag::secondary().small().text_color(theme.foreground).child(
        h_flex()
            .gap_1()
            .items_center()
            .children(icon.map(|i| i.xsmall()))
            .child(stage_label(stage)),
    )
}

/// 16:9 frame for YouTube's thumbnail; an icon stands in until it exists.
fn thumbnail(path: Option<&PathBuf>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let frame = div()
        .flex_shrink_0()
        .w(px(112.))
        .h(px(63.))
        .rounded(theme.radius)
        .overflow_hidden()
        .bg(theme.muted)
        .border_1()
        .border_color(theme.border);
    match path {
        Some(path) => frame
            .child(img(path.clone()).size_full().rounded(theme.radius).object_fit(ObjectFit::Contain))
            .into_any_element(),
        None => frame
            .flex()
            .items_center()
            .justify_center()
            .child(Icon::new(IconName::Frame).text_color(theme.muted_foreground))
            .into_any_element(),
    }
}

/// One line of text that truncates instead of pushing its neighbours away.
fn one_line(text: impl Into<SharedString>) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(text.into())
}

/// Whether a file or folder is chosen, at a glance: a green check and the
/// name on a tinted chip, or a dashed circle and the muted `empty` text.
fn pick_status(chosen: Option<String>, empty: &'static str, cx: &App) -> Div {
    let theme = cx.theme();
    let row = h_flex()
        .flex_1()
        .min_w_0()
        .gap_2()
        .items_center()
        .px_2()
        .py_1()
        .rounded(theme.radius)
        .border_1();
    match chosen {
        Some(name) => row
            .bg(theme.success.opacity(0.10))
            .border_color(theme.success.opacity(0.45))
            .child(Icon::new(app_icon("circle-check")).small().text_color(theme.success))
            .child(one_line(name).text_sm().text_color(theme.foreground)),
        None => row
            .border_dashed()
            .border_color(theme.border)
            .child(Icon::new(app_icon("circle-dashed")).small().text_color(theme.muted_foreground))
            .child(one_line(empty).text_sm().text_color(theme.muted_foreground)),
    }
}

impl UploaderApp {
    fn set_default_privacy(&mut self, privacy: Privacy) {
        self.default_privacy = privacy;
        self.privacy = privacy;
        self.new_privacy = privacy;
        self.persist();
    }

    fn set_default_after(&mut self, after: AfterUpload) {
        self.default_after = after;
        self.new_after = after;
        self.persist();
    }

    fn privacy_radio(
        &self,
        id: &'static str,
        current: Privacy,
        cx: &mut Context<Self>,
        set: fn(&mut Self, Privacy),
    ) -> RadioGroup {
        RadioGroup::horizontal(id)
            .children(PRIVACY_OPTIONS.map(privacy_label))
            .selected_index(PRIVACY_OPTIONS.iter().position(|p| *p == current))
            .on_change(cx.listener(move |this, ix: &usize, _, cx| {
                set(this, PRIVACY_OPTIONS[*ix]);
                cx.notify();
            }))
    }

    fn after_radio(
        &self,
        id: &'static str,
        current: AfterUpload,
        cx: &mut Context<Self>,
        set: fn(&mut Self, AfterUpload),
    ) -> RadioGroup {
        RadioGroup::vertical(id)
            .children(AfterUpload::ALL.map(|a| a.label()))
            .selected_index(AfterUpload::ALL.iter().position(|a| *a == current))
            .on_change(cx.listener(move |this, ix: &usize, _, cx| {
                set(this, AfterUpload::ALL[*ix]);
                cx.notify();
            }))
    }

    fn after_description(after: AfterUpload) -> &'static str {
        match after {
            AfterUpload::Delete => {
                l("YouTube işlemeyi bitirince dosya geri alınamaz şekilde silinir. Yüklemeden sonra değişen dosyaya dokunulmaz.", "When YouTube finishes processing, the file is deleted permanently. A file that changed after the upload is left alone.")
            }
            AfterUpload::Trash => l("YouTube işlemeyi bitirince dosya Geri Dönüşüm Kutusu'na taşınır.", "When YouTube finishes processing, the file is moved to the Recycle Bin."),
            AfterUpload::MarkDone => l("Dosya yerinde kalır ve bir daha yüklenmez.", "The file stays where it is and is never uploaded again."),
        }
    }

    fn page_title(&self, title: &'static str, detail: Option<String>, cx: &Context<Self>) -> Div {
        v_flex()
            .gap_1()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(title))
            .children(detail.map(|d| div().text_sm().text_color(cx.theme().muted_foreground).child(d)))
    }

    /// Page tabs in the title bar. `occlude` keeps clicks on them from
    /// starting a window drag.
    fn nav(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let tab = |id: &'static str, label: &'static str, icon: IconName, panel: Panel| {
            Button::new(id)
                .label(label)
                .icon(icon)
                .small()
                .ghost()
                .selected(self.panel == panel)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.show_panel(panel, cx)))
        };
        let upload = tab("nav-upload", l("Yükle", "Upload"), IconName::ArrowUp, Panel::Upload);
        let folders = tab("nav-folders", l("Klasörler", "Folders"), IconName::FolderOpen, Panel::Folders);
        let settings = tab("nav-settings", l("Ayarlar", "Settings"), IconName::Settings, Panel::Settings);
        let about = tab("nav-about", l("Hakkında", "About"), IconName::Info, Panel::About);
        h_flex().id("nav").occlude().gap_1().items_center().child(upload).child(folders).child(settings).child(about)
    }

    /// Right side of the title bar: activity counts, update badge, GitHub.
    fn title_actions(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let uploading = self.jobs.iter().filter(|j| j.rec.stage == Stage::Uploading).count();
        let processing = self.jobs.iter().filter(|j| j.rec.stage == Stage::Processing).count();
        let activity = (uploading + processing > 0).then(|| {
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(t!("{uploading} yükleniyor · {processing} işleniyor", "{uploading} uploading · {processing} processing"))
        });
        let badge = self.update.as_ref().map(|release| {
            Button::new("update-badge")
                .label(t!("v{} hazır", "v{} available", release.version))
                .icon(app_icon("download"))
                .small()
                .primary()
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.show_update_dialog(window, cx)))
        });
        h_flex()
            .id("title-actions")
            .occlude()
            .gap_2()
            .items_center()
            .pr_2()
            .children(activity)
            .children(badge)
            .child(
                Button::new("github")
                    .icon(app_icon("github"))
                    .small()
                    .ghost()
                    .tooltip(l("Projeyi GitHub'da aç", "Open the project on GitHub"))
                    .on_click(|_, _, cx| cx.open_url(update::REPO_URL)),
            )
    }

    fn check_updates(&mut self, manual: bool, cx: &mut Context<Self>) {
        if self.update_busy {
            return;
        }
        self.update_busy = true;
        cx.notify();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = update::releases().map_err(|e| format!("{e:#}"));
            let _ = tx.send_blocking((0, Event::UpdateChecked { result, manual }));
        });
    }

    fn on_update_checked(
        &mut self,
        result: Result<Vec<update::Release>, String>,
        manual: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.update_busy = false;
        let releases = match result {
            Ok(releases) => releases,
            Err(e) => {
                if manual {
                    self.notice = t!("Güncellemeler denetlenemedi: {e}", "Could not check for updates: {e}").into();
                }
                cx.notify();
                return;
            }
        };
        self.update = releases.first().filter(|r| update::is_newer(&r.version, update::CURRENT)).cloned();
        self.releases = Some(releases);
        match &self.update {
            Some(release) => {
                let skipped = self.skipped_version.as_deref() == Some(release.version.as_str());
                // The Store updates its own installs, so there it only answers a question.
                if manual || !(skipped || desktop::from_store()) {
                    self.show_update_dialog(window, cx);
                }
            }
            None if manual => {
                self.info = t!("En güncel sürümü kullanıyorsun (v{}).", "You are on the latest version (v{}).", update::CURRENT).into();
            }
            None if self.welcome_update => self.show_changelog(update::CURRENT.to_string(), true, window, cx),
            None => {}
        }
        if self.welcome_update {
            self.welcome_update = false;
            self.last_seen_version = Some(update::CURRENT.to_string());
            self.persist();
        }
        cx.notify();
    }

    fn show_update_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(release) = self.update.clone() else {
            return;
        };
        let this = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, cx| {
            let body = notes_or_placeholder(&release);
            let (skip, install) = (this.clone(), this.clone());
            let page = release.page.clone();
            let store = desktop::from_store();
            let has_msix = release.msix.is_some() && !store;
            let when = match &release.date {
                Some(date) => t!("Şu an v{} kullanıyorsun · yayın: {}", "You have v{} · released {}", update::CURRENT, date),
                None => t!("Şu an v{} kullanıyorsun", "You have v{}", update::CURRENT),
            };
            dialog
                .title(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(Icon::new(app_icon("sparkles")).text_color(cx.theme().primary))
                        .child(t!("Yeni sürüm: v{}", "New version: v{}", release.version)),
                )
                .w(px(520.))
                .entrance(DialogEntrance::FadeSlide)
                .child(dialog_body(
                    "update",
                    Some(div().text_sm().text_color(cx.theme().muted_foreground).child(when)),
                    TextView::markdown("update-notes-md", body),
                    px(300.),
                    cx,
                ))
                .footer(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(
                            Button::new("update-skip")
                                .label(l("Bu sürümü atla", "Skip this version"))
                                .ghost()
                                .on_click(move |_, window, cx| {
                                    let _ = skip.update(cx, |this, cx| {
                                        this.skipped_version = this.update.as_ref().map(|r| r.version.clone());
                                        this.persist();
                                        cx.notify();
                                    });
                                    window.close_dialog(cx);
                                }),
                        )
                        .child(div().flex_1())
                        .child(
                            Button::new("update-later")
                                .label(l("Sonra", "Later"))
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        )
                        .child(
                            Button::new("update-install")
                                .primary()
                                .icon(app_icon(if has_msix { "download" } else { "external-link" }))
                                .label(if has_msix {
                                    l("İndir ve kur", "Download and install")
                                } else if store {
                                    l("Microsoft Store'u aç", "Open Microsoft Store")
                                } else {
                                    l("Sürüm sayfasını aç", "Open release page")
                                })
                                .on_click(move |_, window, cx| {
                                    if has_msix {
                                        let _ = install.update(cx, |this, cx| this.download_update(cx));
                                    } else if store {
                                        cx.open_url("ms-windows-store://downloadsandupdates");
                                    } else {
                                        cx.open_url(&page);
                                    }
                                    window.close_dialog(cx);
                                }),
                        ),
                )
        });
    }

    fn download_update(&mut self, cx: &mut Context<Self>) {
        let Some(release) = self.update.clone() else {
            return;
        };
        self.update_busy = true;
        self.info = t!("v{} indiriliyor…", "Downloading v{}…", release.version).into();
        cx.notify();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = update::download(&release).map_err(|e| format!("{e:#}"));
            let _ = tx.send_blocking((0, Event::UpdateDownloaded(result)));
        });
    }

    /// What changed in `version`, from its GitHub release. `after_update`
    /// words the title as a welcome after installing it.
    fn show_changelog(&mut self, version: String, after_update: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(notes) = self.releases.iter().flatten().find(|r| r.version == version).cloned() else {
            return;
        };
        window.open_dialog(cx, move |dialog, _, cx| {
            let title = if after_update {
                t!("v{} sürümüne güncellendi", "Updated to v{}", notes.version)
            } else {
                t!("v{} ile gelenler", "What's in v{}", notes.version)
            };
            dialog
                .title(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(Icon::new(app_icon(if after_update { "sparkles" } else { "scroll-text" })).text_color(cx.theme().primary))
                        .child(title),
                )
                .w(px(480.))
                .entrance(DialogEntrance::FadeSlide)
                .child(dialog_body(
                    "changelog",
                    notes.date.clone().map(|date| div().text_sm().text_color(cx.theme().muted_foreground).child(date)),
                    TextView::markdown("changelog-md", notes_or_placeholder(&notes)),
                    px(320.),
                    cx,
                ))
                .footer(
                    h_flex().w_full().justify_end().child(
                        Button::new("changelog-ok")
                            .primary()
                            .label(l("Tamam", "OK"))
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
                )
        });
    }

    fn maybe_ask_for_star(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let due = self.star.record(now_unix() / 86_400);
        // Not over another dialog; the next start asks instead.
        if due && self.onboarding_done && !window.has_active_dialog(cx) {
            self.star.asked = true;
            window.open_dialog(cx, |dialog, _, cx| {
                dialog
                    .title(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(Icon::new(app_icon("star")).text_color(cx.theme().primary))
                            .child(l("Uplech hoşuna gitti mi?", "Do you like Uplech?")),
                    )
                    .w(px(420.))
                    .entrance(DialogEntrance::FadeSlide)
                    .child(div().text_color(cx.theme().muted_foreground).child(l(
                        "Ücretsiz ve açık kaynak. Beğendiysen GitHub'da bir yıldız bırakman yeter.",
                        "It is free and open source. If you like it, a star on GitHub is all it takes.",
                    )))
                    .footer(
                        h_flex()
                            .w_full()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("star-close")
                                    .label(l("Kapat", "Close"))
                                    .on_click(|_, window, cx| window.close_dialog(cx)),
                            )
                            .child(Button::new("star-give").primary().icon(app_icon("star")).label(l("Yıldız ver", "Give a star")).on_click(
                                |_, window, cx| {
                                    cx.open_url(update::REPO_URL);
                                    window.close_dialog(cx);
                                },
                            )),
                    )
            });
        }
        self.persist();
    }

    /// The standing request on the About page. Following it also cancels the dialog.
    fn star_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .w_full()
            .gap_3()
            .items_center()
            .p_4()
            .rounded(px(14.))
            .bg(theme.secondary)
            .child(Icon::new(app_icon("star")).text_color(theme.primary))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(l("Uplech'i beğendin mi?", "Enjoying Uplech?")))
                    .child(div().text_sm().text_color(theme.muted_foreground).child(l(
                        "GitHub'da bir yıldız bırak, bana çok destek olur.",
                        "Leave a star on GitHub, it helps me a lot.",
                    ))),
            )
            .child(Button::new("star-card").primary().small().label(l("Yıldız ver", "Give a star")).on_click(cx.listener(
                |this, _: &ClickEvent, _, cx| {
                    cx.open_url(update::REPO_URL);
                    this.star.asked = true;
                    this.persist();
                },
            )))
    }

    fn confirm_reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, cx| {
            let this = this.clone();
            alert
                .icon(Icon::new(IconName::TriangleAlert).text_color(cx.theme().warning))
                .ok_variant(ButtonVariant::Danger)
                .title(l("Bütün ayarlar sıfırlansın mı?", "Reset all settings?"))
                .description(l(
                    "Görünüm, varsayılanlar, uygulama ve video ayarları ilk hâline döner. Kuyruk, klasörler ve Google girişin silinmez.",
                    "Appearance, defaults, app and video settings go back to how they started. The queue, folders and your Google sign-in stay.",
                ))
                .show_cancel(true)
                .ok_text(l("Sıfırla", "Reset"))
                .cancel_text(l("Vazgeç", "Cancel"))
                .on_ok(move |_, window, cx| {
                    let _ = this.update(cx, |this, cx| this.reset_settings(window, cx));
                    true
                })
        });
    }

    fn reset_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let d = queue::Saved::default();
        self.set_theme(d.theme_choice(), window, cx);
        self.default_privacy = d.default_privacy;
        self.privacy = d.default_privacy;
        self.new_privacy = d.default_privacy;
        self.default_after = d.default_after;
        self.new_after = d.default_after;
        self.max_parallel = d.max_parallel;
        self.parallel_slider.update(cx, |s, cx| s.set_value(d.max_parallel as f32, window, cx));
        self.scan_secs = d.scan_secs;
        self.set_reduce_motion(d.reduce_motion, cx);
        self.scan_slider.update(cx, |s, cx| s.set_value(sync::scan_step_index(d.scan_secs) as f32, window, cx));
        self.notifications = d.notifications;
        self.close_to_tray = d.close_to_tray;
        self.set_rate_limit(d.rate_limit, cx);
        if self.autostart {
            self.set_autostart(false, cx);
        }
        self.video_defaults = d.video_defaults.clone();
        self.made_for_kids = d.video_defaults.made_for_kids;
        for input in [self.default_tags.clone(), self.tags.clone()] {
            input.update(cx, |s, cx| s.set_value(d.video_defaults.tags.clone(), window, cx));
        }
        let category = SharedString::from(d.video_defaults.category_id.clone());
        for select in [self.default_category.clone(), self.category.clone()] {
            select.update(cx, |s, cx| s.set_selected_value(&category, window, cx));
        }
        self.skipped_version = None;
        // Last: rebuilds the selects in the new language and saves.
        self.set_language(d.language, window, cx);
        self.info = l("Ayarlar sıfırlandı.", "Settings were reset.").into();
        cx.notify();
    }

    /// Top of Settings, like the Kick app's About: identity, version card
    /// (opens GitHub), developer card, and the release notes list.
    fn about_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        // Shown instead of the list while there is nothing to list.
        let empty = match &self.releases {
            Some(list) if !list.is_empty() => None,
            Some(_) => Some(l("Henüz yayınlanmış bir sürüm yok.", "No release has been published yet.")),
            None if self.update_busy => Some(l("Sürüm notları GitHub'dan alınıyor…", "Loading the release notes from GitHub…")),
            None => Some(l(
                "Sürüm notları alınamadı. İnternet bağlantını kontrol edip güncellemeleri yeniden denetle.",
                "Could not load the release notes. Check your internet connection, then check for updates again.",
            )),
        };
        // Like Kick: "Last updated: date time (1 week ago)". The installed
        // exe's time is when this version arrived on the machine.
        let updated = installed_at().map(|at| {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(at, |d| d.as_secs());
            let when = format!("{} ({})", extras::display_date_time(at), extras::relative_time(now.saturating_sub(at)));
            t!("Son güncelleme: {}", "Last updated: {}", when)
        });
        let card = |id: &'static str| v_flex().id(id).w_full().items_center().gap_0p5().p_4().rounded(px(14.)).cursor_pointer();
        let releases: Vec<_> = self
            .releases
            .iter()
            .flatten()
            .map(|notes| {
                let version = notes.version.clone();
                let summary = notes
                    .notes()
                    .lines()
                    .find(|line| !line.trim().is_empty() && !line.starts_with('#'))
                    .unwrap_or("")
                    .trim_start_matches(['-', '*', ' '])
                    .to_string();
                let current = version == update::CURRENT;
                h_flex()
                    .id(SharedString::from(format!("release-{version}")))
                    .w_full()
                    .gap_3()
                    .items_center()
                    .px_3()
                    .py_2()
                    .rounded(theme.radius)
                    .cursor_pointer()
                    .hover(|s| s.bg(theme.secondary_hover))
                    .child(Icon::new(app_icon("scroll-text")).small().text_color(theme.muted_foreground))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("v{version}")))
                                    .when(current, |this| this.child(Tag::secondary().small().child(l("Kullandığın", "Current"))))
                                    .children(notes.date.clone().map(|d| div().text_xs().text_color(theme.muted_foreground).child(d))),
                            )
                            .child(one_line(summary).text_sm().text_color(theme.muted_foreground)),
                    )
                    .child(Icon::new(IconName::ChevronRight).small().text_color(theme.muted_foreground))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.show_changelog(version.clone(), false, window, cx)
                    }))
            })
            .collect();
        v_flex()
            .gap_3()
            .child(
                v_flex()
                    .items_center()
                    .gap_2()
                    .pt_2()
                    .child(img(ImageSource::Image(self.logo.clone())).size(px(56.)))
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.primary)
                            .child("Uplech"),
                    ),
            )
            .child(
                card("about-version")
                    .bg(theme.secondary)
                    .hover(|s| s.bg(theme.secondary_hover))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(t!("Sürüm {}", "Version {}", update::CURRENT)))
                    .children(updated.map(|line| div().text_sm().text_center().text_color(theme.muted_foreground).child(line)))
                    .child(
                        h_flex()
                            .gap_1p5()
                            .items_center()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(Icon::new(app_icon("github")).small())
                            .child(l("Projeyi GitHub'da incelemek için tıkla", "Click to view the project on GitHub")),
                    )
                    .on_click(|_, _, cx| cx.open_url(update::REPO_URL)),
            )
            .child(
                card("about-developer")
                    .bg(theme.primary.opacity(0.12))
                    .border_1()
                    .border_color(theme.primary.opacity(0.45))
                    .hover(|s| s.bg(theme.primary.opacity(0.18)))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(l("lechixy tarafından geliştirildi", "Developed by lechixy")))
                    .child(div().text_sm().text_color(theme.primary).child(l("Sadece senin için 💖", "Just for you 💖")))
                    .on_click(|_, _, cx| cx.open_url("https://github.com/lechixy")),
            )
            .child(self.star_card(cx))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .pt_2()
                    .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child(l("Değişiklik günlüğü", "Changelog")))
                    .child(
                        Button::new("check-updates")
                            .label(if self.update_busy {
                                l("Denetleniyor…", "Checking…")
                            } else {
                                l("Güncellemeleri denetle", "Check for updates")
                            })
                            .icon(app_icon("refresh-cw"))
                            .small()
                            .loading(self.update_busy)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.check_updates(true, cx))),
                    )
                    .child(
                        Button::new("all-releases")
                            .label(l("Tüm sürümler", "All releases"))
                            .icon(app_icon("external-link"))
                            .small()
                            .ghost()
                            .on_click(|_, _, cx| cx.open_url(update::RELEASES_URL)),
                    ),
            )
            .children(empty.map(|text| div().px_3().py_2().text_sm().text_color(theme.muted_foreground).child(text)))
            .child(v_flex().gap_0p5().children(releases))
            .child(legal_links("about", cx))
    }

    fn upload_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let pending_label = match self.pending.as_slice() {
            [] => None,
            [one] => Some(file_name(one)),
            many => Some(t!("{} dosya seçildi", "{} files selected", many.len())),
        };
        let title_note = if self.pending.len() > 1 {
            l("Birden çok dosyada her videonun başlığı dosya adı olur.", "With several files, each video is titled after its file name.")
        } else {
            l("Boş bırakılırsa dosya adı kullanılır.", "Leave empty to use the file name.")
        };
        GroupBox::new()
            .outline()
            .child(
                Form::new()
                    .label_layout(Axis::Horizontal)
                    .label_width(px(110.))
                    .child(
                        Field::new().label_fn(field_label("film", l("Videolar", "Videos"))).description(l("Videoları pencereye sürükleyip de bırakabilirsin.", "You can also drag videos onto the window.")).child(
                            h_flex()
                                .w_full()
                                .gap_2()
                                .items_center()
                                .child(pick_status(pending_label, l("Henüz video seçilmedi", "No video chosen yet"), cx))
                                .child(
                                    Button::new("pick-video")
                                        .label(l("Seç…", "Choose…"))
                                        .icon(IconName::FolderOpen)
                                        .small()
                                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                            this.pick_videos(window, cx)
                                        })),
                                ),
                        ),
                    )
                    .child(
                        Field::new()
                            .label_fn(field_label("type", l("Başlık", "Title")))
                            .description(title_note)
                            .child(Input::new(&self.title)),
                    )
                    .child(Field::new().label_fn(field_label("text-align-start", l("Açıklama", "Description"))).child(Textarea::new(&self.description).h(px(64.))))
                    .child(Field::new().label_fn(field_label("eye", l("Görünürlük", "Visibility"))).child(self.privacy_radio(
                        "privacy",
                        self.privacy,
                        cx,
                        |this, p| this.privacy = p,
                    )))
                    .child(
                        Field::new().child(
                            Button::new("details")
                                .label(if self.show_details {
                                    l("Ayrıntıları gizle", "Hide details")
                                } else {
                                    l("Kategori, etiket, liste, zamanlama, küçük resim, altyazı…", "Category, tags, playlist, schedule, thumbnail, captions…")
                                })
                                .icon(if self.show_details { IconName::ChevronUp } else { IconName::ChevronDown })
                                .small()
                                .ghost()
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.show_details = !this.show_details;
                                    cx.notify();
                                })),
                        ),
                    )
                    .children(if self.show_details { self.detail_fields(cx) } else { Vec::new() })
                    .footer(
                        Button::new("enqueue")
                            .primary()
                            .label(l("Kuyruğa ekle", "Add to queue"))
                            .icon(IconName::Plus)
                            .disabled(self.pending.is_empty())
                            .when(self.pending.is_empty(), |this| {
                                this.tooltip(l("Önce yüklenecek videoyu seç ya da pencereye sürükle", "Choose a video first, or drag one onto the window"))
                            })
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.enqueue(window, cx))),
                    ),
            )
            .into_any_element()
    }

    fn playlist_field(&self, id: &'static str, select: &ChoiceSelect, cx: &mut Context<Self>) -> Field {
        Field::new()
            .label_fn(field_label("list-video", l("Oynatma listesi", "Playlist")))
            .description(if self.playlists.is_empty() {
                l("Kanalının listelerini görmek için Yenile'ye bas.", "Press Refresh to load your channel's playlists.")
            } else {
                l("Video yüklenince listeye eklenir.", "The video is added once it is uploaded.")
            })
            .child(
                h_flex()
                    .w_full()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().min_w_0().child(Select::new(select).menu_max_h(px(280.))))
                    .child(
                        Button::new(id)
                            .label(l("Yenile", "Refresh"))
                            .icon(IconName::RefreshCw)
                            .small()
                            .loading(self.playlists_loading)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.load_playlists(cx))),
                    ),
            )
    }

    /// A chosen file with Choose… and a clear button.
    fn file_field(
        &self,
        id: &'static str,
        file: Option<&PathBuf>,
        empty: &'static str,
        cx: &mut Context<Self>,
        pick: fn(&mut Self, &mut Window, &mut Context<Self>),
        clear: fn(&mut Self),
    ) -> Div {
        h_flex()
            .w_full()
            .gap_2()
            .items_center()
            .child(pick_status(file.map(|p| file_name(p)), empty, cx))
            .children(file.map(|_| {
                Button::new(SharedString::from(format!("{id}-clear")))
                    .icon(IconName::Close)
                    .small()
                    .ghost()
                    .tooltip(l("Kaldır", "Remove"))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        clear(this);
                        cx.notify();
                    }))
            }))
            .child(
                Button::new(id)
                    .label(l("Seç…", "Choose…"))
                    .icon(IconName::File)
                    .small()
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| pick(this, window, cx))),
            )
    }

    fn detail_fields(&self, cx: &mut Context<Self>) -> Vec<Field> {
        vec![
            Field::new().label_fn(field_label("shapes", l("Kategori", "Category"))).child(Select::new(&self.category).menu_max_h(px(280.))),
            Field::new()
                .label_fn(field_label("tags", l("Etiketler", "Tags")))
                .description(l("Virgülle ayır. Toplam 500 karakter.", "Separate with commas. 500 characters in total."))
                .child(Input::new(&self.tags)),
            Field::new()
                .label_fn(field_label("baby", l("Kitle", "Audience")))
                .description(l("YouTube bunu her video için sorar (COPPA).", "YouTube asks this for every video (COPPA)."))
                .child(
                    Switch::new("kids")
                        .label(l("Çocuklar için yapıldı", "Made for kids"))
                        .checked(self.made_for_kids)
                        .on_change(cx.listener(|this, on: &bool, _, cx| {
                            this.made_for_kids = *on;
                            cx.notify();
                        })),
                ),
            self.playlist_field("refresh-playlists", &self.playlist, cx),
            Field::new()
                .label_fn(field_label("calendar-clock", l("Yayın zamanı", "Publish at")))
                .description(l(
                    "YYYY-AA-GG SS:DD, yerel saat. Doluysa video o zamana kadar gizli kalır, sonra herkese açılır.",
                    "YYYY-MM-DD HH:MM, local time. If set, the video stays private until then and goes public at that time.",
                ))
                .child(Input::new(&self.schedule_at)),
            Field::new()
                .label_fn(field_label("image", l("Küçük resim", "Thumbnail")))
                .description(l(
                    "JPG veya PNG, en çok 2 MB, 1280×720 önerilir. Hesabın telefonla doğrulanmış olmalı.",
                    "JPG or PNG, at most 2 MB, 1280×720 recommended. Your account must be phone-verified.",
                ))
                .child(self.file_field(
                    "pick-thumbnail",
                    self.custom_thumbnail.as_ref(),
                    l("YouTube seçsin", "Let YouTube choose"),
                    cx,
                    Self::pick_thumbnail,
                    |this| this.custom_thumbnail = None,
                )),
            Field::new()
                .label_fn(field_label("captions", l("Altyazı", "Captions")))
                .description(l("SRT veya VTT dosyası ve dil kodu (tr, en…).", "An SRT or VTT file and its language code (en, tr…)."))
                .child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .items_center()
                        .child(div().flex_1().min_w_0().child(self.file_field(
                            "pick-captions",
                            self.captions.as_ref(),
                            l("Yok", "None"),
                            cx,
                            Self::pick_captions,
                            |this| this.captions = None,
                        )))
                        .child(div().w(px(64.)).child(Input::new(&self.caption_language))),
                ),
        ]
    }

    fn render_folder(&self, folder: &FolderState, now: Instant, cx: &mut Context<Self>) -> AnyElement {
        let id = folder.cfg.id;
        let key = |name: &str| SharedString::from(format!("{name}-folder-{id}"));
        let theme = cx.theme();
        let (muted, border, radius) = (theme.muted_foreground, theme.border, theme.radius_lg);
        let state = if !folder.cfg.enabled {
            l("Durduruldu", "Stopped").to_string()
        } else if self.sync_paused {
            l("Senkron kapalı", "Sync is off").to_string()
        } else if folder.scanning {
            l("Taranıyor…", "Scanning…").to_string()
        } else {
            match folder.last_scan {
                Some(t) => t!(
                    "{} · {} önce tarandı",
                    "{} · scanned {} ago",
                    folder.last_result,
                    queue::format_duration(now.duration_since(t)).trim_start_matches('~')
                ),
                None => l("Henüz taranmadı", "Not scanned yet").to_string(),
            }
        };
        v_flex()
            .gap_1()
            .p_3()
            .rounded(radius)
            .border_1()
            .border_color(border)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        Switch::new(key("enabled"))
                            .checked(folder.cfg.enabled)
                            .tooltip(l("Bu klasörü izle", "Watch this folder"))
                            .on_change(cx.listener(move |this, _: &bool, _, cx| this.toggle_folder(id, cx))),
                    )
                    .child(one_line(folder.cfg.path.display().to_string()).font_weight(FontWeight::SEMIBOLD))
                    .child(
                        Button::new(key("scan"))
                            .label(l("Şimdi tara", "Scan now"))
                            .icon(IconName::RefreshCw)
                            .small()
                            .ghost()
                            .loading(folder.scanning)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.scan_folders(true, cx))),
                    )
                    .child(
                        Button::new(key("remove"))
                            .label(l("Kaldır", "Remove"))
                            .small()
                            .ghost()
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove_folder(id, cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap_1()
                    .child(Tag::secondary().small().child(privacy_label(folder.cfg.privacy)))
                    .child(Tag::secondary().small().child(folder.cfg.after.label()))
                    .children((folder.cfg.title_template != sync::DEFAULT_TEMPLATE).then(|| {
                        Tag::secondary().small().child(t!("Başlık: {}", "Title: {}", folder.cfg.title_template))
                    }))
                    .children(folder.cfg.playlist_id.as_ref().map(|id| {
                        let name = self.playlists.iter().find(|(p, _)| p == id).map_or(id.as_str(), |(_, t)| t.as_str());
                        Tag::secondary().small().child(t!("Liste: {}", "Playlist: {}", name))
                    })),
            )
            .child(div().text_xs().text_color(muted).child(state))
            .into_any_element()
    }

    fn folders_page(&self, now: Instant, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<_> = self.folders.iter().map(|f| self.render_folder(f, now, cx)).collect();
        let new_folder = self
            .new_folder
            .as_ref()
            .map(|p| p.display().to_string());
        let add = GroupBox::new().outline().title(l("Klasör ekle", "Add folder")).child(
            Form::new()
                .label_layout(Axis::Horizontal)
                .label_width(px(130.))
                .child(
                    Field::new().label_fn(field_label("folder", l("Klasör", "Folder"))).child(
                        h_flex()
                            .w_full()
                            .gap_2()
                            .items_center()
                            .child(pick_status(new_folder, l("Henüz klasör seçilmedi", "No folder chosen yet"), cx))
                            .child(
                                Button::new("pick-folder")
                                    .label(l("Seç…", "Choose…"))
                                    .icon(IconName::FolderOpen)
                                    .small()
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                        this.pick_new_folder(window, cx)
                                    })),
                            ),
                    ),
                )
                .child(
                    Field::new()
                        .label_fn(field_label("text-cursor-input", l("Başlık şablonu", "Title template")))
                        .description(l(
                            "{name} dosya adı, {folder} klasör adı, {date} dosyanın tarihi.",
                            "{name} file name, {folder} folder name, {date} the file's date.",
                        ))
                        .child(Input::new(&self.new_template)),
                )
                .child(self.playlist_field("refresh-playlists-folder", &self.new_playlist, cx))
                .child(Field::new().label_fn(field_label("eye", l("Görünürlük", "Visibility"))).child(self.privacy_radio(
                    "new-privacy",
                    self.new_privacy,
                    cx,
                    |this, p| this.new_privacy = p,
                )))
                .child(
                    Field::new()
                        .label_fn(field_label("trash", l("Yükleme sonrası", "After upload")))
                        .description(Self::after_description(self.new_after))
                        .child(self.after_radio("new-after", self.new_after, cx, |this, a| this.new_after = a)),
                )
                .child(
                    Field::new().label_fn(field_label("files", l("Mevcut videolar", "Existing videos"))).child(
                        Switch::new("include-existing")
                            .label(l("Klasörde şu an olanları da yükle", "Also upload videos already in the folder"))
                            .checked(self.new_include_existing)
                            .on_change(cx.listener(|this, value: &bool, _, cx| {
                                this.new_include_existing = *value;
                                cx.notify();
                            })),
                    ),
                )
                .footer(
                    Button::new("add-folder")
                        .primary()
                        .label(l("İzlemeye başla", "Start watching"))
                        .disabled(self.new_folder.is_none())
                        .when(self.new_folder.is_none(), |this| {
                            this.tooltip(l("Önce izlenecek klasörü seç", "Choose the folder to watch first"))
                        })
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.add_folder(cx))),
                ),
        );
        v_flex()
            .gap_3()
            .children((!self.folders.is_empty() && self.sync_paused).then(|| {
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(l("Senkron kapalı. Ayarlar'dan açabilirsin.", "Sync is off. Turn it on in Settings."))
            }))
            .child(v_flex().gap_2().children(rows))
            .child(add)
            .into_any_element()
    }

    fn settings_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let secret = self.client.as_ref().and_then(|c| c.file()).map(file_name);
        let signed_in = self.storage.tokens.has_token();
        let section = |title: &'static str| GroupBox::new().outline().title(title);
        let form = || Form::new().label_layout(Axis::Horizontal).label_width(px(170.));
        v_flex()
            .gap_4()
            .child(
                section(l("Görünüm", "Appearance")).child(
                    form()
                        .child(
                            Field::new().label_fn(field_label("languages", l("Dil", "Language"))).child(
                                RadioGroup::horizontal("language")
                                    .children(Language::ALL.map(|lang| lang.label()))
                                    .selected_index(Language::ALL.iter().position(|lang| *lang == self.language))
                                    .on_change(cx.listener(|this, ix: &usize, window, cx| {
                                        this.set_language(Language::ALL[*ix], window, cx)
                                    })),
                            ),
                        )
                        .child(
                        Field::new().label_fn(field_label("sun-moon", l("Tema", "Theme"))).child(
                            RadioGroup::horizontal("theme")
                                .children(queue::ThemeChoice::ALL.map(|t| t.label()))
                                .selected_index(queue::ThemeChoice::ALL.iter().position(|t| *t == self.theme))
                                .on_change(cx.listener(|this, ix: &usize, window, cx| {
                                    this.set_theme(queue::ThemeChoice::ALL[*ix], window, cx);
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(
                        Field::new()
                            .label_fn(field_label("sparkles", l("Animasyonlar", "Animations")))
                            .description(l(
                                "Kapalıyken Windows'un ayarına uyulur: Erişilebilirlik > Görsel efektler > Animasyon efektleri kapalıysa animasyonlar zaten azalır.",
                                "When off, Windows decides: with Accessibility > Visual effects > Animation effects turned off, animations are reduced anyway.",
                            ))
                            .child(
                                Switch::new("reduce-motion")
                                    .label(l("Animasyonları azalt", "Reduce animations"))
                                    .checked(self.reduce_motion)
                                    .on_change(cx.listener(|this, on: &bool, _, cx| this.set_reduce_motion(*on, cx))),
                            ),
                    ),
                ),
            )
            .child(
                section(l("Google hesabı", "Google account")).child(
                    form()
                        .child(
                            Field::new()
                                .label_fn(field_label("circle-user", l("Oturum", "Sign-in")))
                                .description(l(
                                    "Giriş bilgisi Windows Kimlik Bilgisi Yöneticisi'nde saklanır.",
                                    "The sign-in is kept in Windows Credential Manager.",
                                ))
                                .child(
                                    h_flex()
                                        .w_full()
                                        .gap_2()
                                        .items_center()
                                        .child(one_line(if signed_in {
                                            l("Giriş yapıldı", "Signed in")
                                        } else {
                                            l("Giriş yapılmadı", "Not signed in")
                                        }))
                                        .child(
                                            Button::new("sign-out")
                                                .label(l("Çıkış yap", "Sign out"))
                                                .small()
                                                .disabled(!signed_in)
                                                .when(!signed_in, |this| this.tooltip(l("Zaten giriş yapılmamış", "You are not signed in")))
                                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.sign_out(window, cx))),
                                        ),
                                ),
                        )
                        .child(
                            Field::new()
                                .label_fn(field_label("hard-drive", l("Veri klasörü", "Data folder")))
                                .description(l(
                                    "Kuyruk, ayarlar ve küçük resimler burada durur.",
                                    "Queue, settings and thumbnails are kept here.",
                                ))
                                .child(
                                    h_flex()
                                        .w_full()
                                        .gap_2()
                                        .items_center()
                                        .child(one_line(self.storage.dir.display().to_string()))
                                        .child(
                                            Button::new("open-data")
                                                .label(l("Aç", "Open"))
                                                .icon(IconName::FolderOpen)
                                                .small()
                                                .on_click({
                                                    let dir = self.storage.dir.clone();
                                                    move |_, _, _| {
                                                        let _ = open::that(&dir);
                                                    }
                                                }),
                                        ),
                                ),
                        )
                        // Only when building from source: official builds have a client.
                        .when(!oauth::has_built_in_client(), |form| {
                            form.child(
                        Field::new()
                            .label_fn(field_label("key-round", l("OAuth istemcisi", "OAuth client")))
                            .description(l("Google Cloud'dan indirilen client_secret.json. Giriş tarayıcıda yapılır.", "The client_secret.json downloaded from Google Cloud. You sign in in the browser."))
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap_2()
                                    .items_center()
                                    .child(pick_status(secret, l("Henüz dosya seçilmedi", "No file chosen yet"), cx))
                                    .child(
                                        Button::new("pick-secret")
                                            .label(l("Seç…", "Choose…"))
                                            .icon(IconName::File)
                                            .small()
                                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                                this.pick_secret(window, cx)
                                            })),
                                    ),
                            ),
                            )
                        }),
                ),
            )
            .child(
                section(l("Yükleme", "Uploads")).child(
                    form()
                        .child(
                            Field::new()
                                .label_fn(field_label("layers", l("Eşzamanlı yükleme", "Parallel uploads")))
                                .description(l("Aynı anda kaç dosya gönderilir. İşlenen videolar bu sayıya girmez.", "How many files are sent at once. Videos being processed don't count."))
                                .child(slider_row(
                                    Slider::new(&self.parallel_slider),
                                    self.max_parallel.to_string(),
                                    cx,
                                )),
                        )
                        .child(
                            Field::new()
                                .label_fn(field_label("eye", l("Varsayılan görünürlük", "Default visibility")))
                                .description(l("Yeni yüklemeler ve yeni eklenen klasörler bununla başlar.", "New uploads and new folders start with this."))
                                .child(self.privacy_radio(
                                    "default-privacy",
                                    self.default_privacy,
                                    cx,
                                    Self::set_default_privacy,
                                )),
                        ),
                ),
            )
            .child(
                section(l("Klasör senkronu", "Folder sync")).child(
                    form()
                        .child(
                            Field::new()
                                .label_fn(field_label("folder-sync", l("Senkron", "Sync")))
                                .description(
                                    l("Yalnızca uygulama açıkken (tepsideyken de) çalışır.", "Runs only while the app is running, also in the tray."),
                                )
                                .child(
                                    Switch::new("sync")
                                        .label(l("Klasörleri izle", "Watch folders"))
                                        .checked(!self.sync_paused)
                                        .on_change(cx.listener(|this, on: &bool, _, cx| {
                                            this.set_sync_paused(!*on, cx)
                                        })),
                                ),
                        )
                        .child(
                            Field::new()
                                .label_fn(field_label("refresh-cw", l("Tarama sıklığı", "Scan interval")))
                                .description(l(
                                    "Klasörlere ne sıklıkla bakılır. Yeni bir dosya, yazılması bittiğini doğrulamak için 15 sn sonra bir kez daha kontrol edilir.",
                                    "How often folders are checked. A new file is checked once more 15 s later to confirm it finished writing.",
                                ))
                                .child(slider_row(
                                    Slider::new(&self.scan_slider).disabled(self.sync_paused),
                                    sync::interval_label(self.scan_secs),
                                    cx,
                                )),
                        )
                        .child(
                            Field::new()
                                .label_fn(field_label("trash", l("Yükleme sonrası", "After upload")))
                                .description(Self::after_description(self.default_after))
                                .child(self.after_radio(
                                    "default-after",
                                    self.default_after,
                                    cx,
                                    Self::set_default_after,
                                )),
                        ),
                ),
            )
            .child(
                section(l("Video varsayılanları", "Video defaults")).child(
                    form()
                        .child(
                            Field::new()
                                .label_fn(field_label("shapes", l("Kategori", "Category")))
                                .description(l("Yeni yüklemeler ve klasör senkronu bununla başlar.", "New uploads and folder sync use this."))
                                .child(Select::new(&self.default_category).menu_max_h(px(280.))),
                        )
                        .child(Field::new().label_fn(field_label("tags", l("Etiketler", "Tags"))).child(Input::new(&self.default_tags)))
                        .child(
                            Field::new().label_fn(field_label("baby", l("Kitle", "Audience"))).child(
                                Switch::new("default-kids")
                                    .label(l("Çocuklar için yapıldı", "Made for kids"))
                                    .checked(self.video_defaults.made_for_kids)
                                    .on_change(cx.listener(|this, on: &bool, _, cx| {
                                        this.video_defaults.made_for_kids = *on;
                                        this.made_for_kids = *on;
                                        this.persist();
                                        cx.notify();
                                    })),
                            ),
                        ),
                ),
            )
            .child(
                section(l("Uygulama", "App")).child(
                    form()
                        .child(
                            Field::new()
                                .label_fn(field_label("app-window", l("Kapatınca", "On close")))
                                .description(l(
                                    "Açıkken pencereyi kapatmak uygulamayı tepsiye gizler; çıkmak için tepsi simgesinin menüsünü kullan.",
                                    "When on, closing the window hides the app in the tray; quit from the tray icon's menu.",
                                ))
                                .child(
                                    Switch::new("close-to-tray")
                                        .label(l("Tepsiye küçült, çalışmaya devam et", "Hide in the tray and keep running"))
                                        .checked(self.close_to_tray)
                                        .on_change(cx.listener(|this, on: &bool, _, cx| {
                                            this.close_to_tray = *on;
                                            this.persist();
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            Field::new()
                                .label_fn(field_label("power", l("Windows ile başlat", "Start with Windows")))
                                .description(l("Oturum açınca tepside başlar.", "Starts in the tray when you sign in."))
                                .child(
                                    Switch::new("autostart")
                                        .label(l("Oturum açınca çalıştır", "Run at sign-in"))
                                        .checked(self.autostart)
                                        .on_change(cx.listener(|this, on: &bool, _, cx| this.set_autostart(*on, cx))),
                                ),
                        )
                        .child(
                            Field::new()
                                .label_fn(field_label("bell", l("Bildirimler", "Notifications")))
                                .description(l("Video hazır olunca ya da yükleme başarısız olunca.", "When a video is ready or an upload fails."))
                                .child(
                                    Switch::new("notifications")
                                        .label(l("Windows bildirimi göster", "Show Windows notifications"))
                                        .checked(self.notifications)
                                        .on_change(cx.listener(|this, on: &bool, _, cx| {
                                            this.notifications = *on;
                                            this.persist();
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            Field::new()
                                .label_fn(field_label("gauge", l("Hız sınırı", "Speed limit")))
                                .description(l("Tüm yüklemelerin toplam hızı. Değişiklik hemen uygulanır.", "For all uploads together. Applies right away."))
                                .child(
                                    RadioGroup::horizontal("rate-limit")
                                        .children(RATE_OPTIONS.map(rate_label))
                                        .selected_index(RATE_OPTIONS.iter().position(|r| *r == self.rate_limit))
                                        .on_change(cx.listener(|this, ix: &usize, _, cx| this.set_rate_limit(RATE_OPTIONS[*ix], cx))),
                                ),
                        ),
                ),
            )
            .child(
                section(l("Sıfırla", "Reset")).child(
                    form().child(
                        Field::new()
                            .label_fn(field_label("rotate-ccw", l("Bütün ayarlar", "All settings")))
                            .description(l(
                                "Ayarları ilk hâline döndürür. Kuyruk, klasörler ve Google girişin kalır.",
                                "Puts settings back to their defaults. The queue, folders and Google sign-in stay.",
                            ))
                            .child(
                                Button::new("reset-settings")
                                    .label(l("Bütün ayarları sıfırla", "Reset all settings"))
                                    .icon(app_icon("rotate-ccw"))
                                    .small()
                                    .danger()
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.confirm_reset(window, cx))),
                            ),
                    ),
                ),
            )
            .into_any_element()
    }

    fn render_job(&self, job: &Job, now: Instant, cx: &mut Context<Self>) -> AnyElement {
        let id = job.rec.id;
        let key = |name: &str| SharedString::from(format!("{name}-{id}"));
        let mut buttons = h_flex().gap_1().flex_shrink_0();
        let stopping = job.controls.pause.load(Ordering::Relaxed);
        match job.rec.stage {
            Stage::Uploading | Stage::Queued => {
                buttons = buttons.child(
                    Button::new(key("pause"))
                        .label(l("Duraklat", "Pause"))
                        .icon(IconName::Pause)
                        .small()
                        .ghost()
                        .loading(stopping && !job.cancel_requested)
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pause(id, cx))),
                );
            }
            Stage::Paused => {
                buttons = buttons.child(
                    Button::new(key("resume"))
                        .label(l("Devam et", "Resume"))
                        .icon(IconName::Play)
                        .small()
                        .ghost()
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.requeue(id, cx))),
                );
            }
            Stage::Failed if job.rec.video_id.is_none() => {
                buttons = buttons.child(
                    Button::new(key("retry"))
                        .label(l("Tekrar dene", "Retry"))
                        .icon(IconName::RefreshCw)
                        .small()
                        .ghost()
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.requeue(id, cx))),
                );
            }
            _ => {}
        }
        if let Some(video_id) = &job.rec.video_id {
            let watch = format!("https://youtu.be/{video_id}");
            let studio = format!("https://studio.youtube.com/video/{video_id}/edit");
            buttons = buttons
                .child(
                    Button::new(key("watch"))
                        .label(l("İzle", "Watch"))
                        .icon(IconName::ExternalLink)
                        .small()
                        .ghost()
                        .on_click(move |_, _, _| {
                            let _ = open::that(&watch);
                        }),
                )
                .child(
                    Button::new(key("studio"))
                        .label("Studio")
                        .icon(IconName::ExternalLink)
                        .small()
                        .ghost()
                        .on_click(move |_, _, _| {
                            let _ = open::that(&studio);
                        }),
                );
        }
        if matches!(job.rec.stage, Stage::Uploading | Stage::Queued | Stage::Paused) {
            buttons = buttons.child(
                Button::new(key("cancel"))
                    .label(l("İptal", "Cancel"))
                    .small()
                    .ghost()
                    .danger()
                    .loading(job.cancel_requested)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.cancel(id, cx))),
            );
        } else if job.rec.stage != Stage::Processing {
            buttons = buttons.child(
                Button::new(key("remove"))
                    .label(l("Kaldır", "Remove"))
                    .small()
                    .ghost()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.remove(id, cx))),
            );
        }

        let theme = cx.theme();
        let detail_color = if job.rec.stage == Stage::Failed { theme.danger } else { theme.muted_foreground };
        let show_progress = matches!(job.rec.stage, Stage::Uploading | Stage::Paused | Stage::Processing);
        let body = v_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(h_flex().child(stage_tag(job.rec.stage, cx)))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(one_line(job.rec.meta.title.clone()).font_weight(FontWeight::SEMIBOLD))
                    .child(buttons),
            )
            .children(show_progress.then(|| {
                // A band sweeps over the filled part of the bar while bytes are moving.
                let moving = job.rec.stage == Stage::Uploading && !stopping;
                div()
                    .relative()
                    .overflow_hidden()
                    .rounded_full()
                    .child(Progress::new(key("progress")).value(job.progress()))
                    .children(moving.then(|| motion::shimmer(key("shimmer"), theme.background, cx)).flatten().map(|band| {
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left_0()
                            .w(relative(job.progress() / 100.))
                            .overflow_hidden()
                            .child(band)
                    }))
            }))
            .child(div().text_xs().text_color(detail_color).child(job.detail(now)))
            .children(job.rec.meta.publish_at.as_ref().map(|at| {
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(t!("Yayın: {}", "Publishes: {}", extras::display_local(at)))
            }))
            .children(job.rec.extras_note.as_ref().filter(|n| !n.is_empty()).map(|note| {
                div().text_xs().text_color(theme.muted_foreground).child(note.clone())
            }));
        let flash_color = if job.rec.stage == Stage::Failed { theme.danger } else { theme.success };
        let flash = job
            .flashed_at
            .filter(|at| now.saturating_duration_since(*at) < Duration::from_millis(1300))
            // Keyed by stage: steady while it plays, fresh for the next change.
            .and_then(|_| motion::flash(SharedString::from(format!("flash-{id}-{:?}", job.rec.stage)), flash_color, cx));
        let card = h_flex()
            .relative()
            .overflow_hidden()
            .gap_3()
            .p_3()
            .items_center()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .children(flash)
            .child(thumbnail(job.rec.thumbnail.as_ref(), cx))
            .child(body);
        motion::enter(card, key("row-in"), 340, 0.0, 0., 10., cx)
    }

    fn queue_section(&self, now: Instant, cx: &mut Context<Self>) -> AnyElement {
        let paused = self.jobs.iter().any(|j| j.rec.stage == Stage::Paused);
        let pausable = self.jobs.iter().any(|j| matches!(j.rec.stage, Stage::Uploading | Stage::Queued));
        let finished = self.jobs.iter().any(|j| j.rec.stage == Stage::Done);
        let rows: Vec<_> = self.jobs.iter().map(|job| self.render_job(job, now, cx)).collect();
        let muted = cx.theme().muted_foreground;
        let list = if rows.is_empty() {
            div()
                .p_6()
                .text_sm()
                .text_color(muted)
                .child(l("Kuyruk boş. Video seçip kuyruğa ekle ya da bir klasörü izlemeye başla.", "The queue is empty. Choose videos to upload or start watching a folder."))
        } else {
            v_flex().gap_2().children(rows)
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(l("Kuyruk", "Queue")))
                    .child(Tag::secondary().small().child(self.jobs.len().to_string()))
                    .child(div().flex_1())
                    .child(
                        Button::new("pause-all")
                            .label(l("Tümünü duraklat", "Pause all"))
                            .icon(IconName::Pause)
                            .small()
                            .ghost()
                            .disabled(!pausable)
                            .when(!pausable, |this| this.tooltip(l("Duraklatılacak yükleme yok", "No upload to pause")))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.pause_all(cx))),
                    )
                    .child(
                        Button::new("resume-all")
                            .label(l("Tümünü sürdür", "Resume all"))
                            .icon(IconName::Play)
                            .small()
                            .ghost()
                            .disabled(!paused)
                            .when(!paused, |this| this.tooltip(l("Duraklatılmış yükleme yok", "No paused upload")))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.resume_all(cx))),
                    )
                    .child(
                        Button::new("clear-done")
                            .label(l("Bitenleri temizle", "Clear finished"))
                            .small()
                            .ghost()
                            .disabled(!finished)
                            .when(!finished, |this| this.tooltip(l("Biten video yok", "No finished video")))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.clear_finished(cx))),
                    ),
            )
            .child(div().id("queue").flex_1().min_h_0().overflow_y_scroll().child(list))
            .into_any_element()
    }
}

impl Render for UploaderApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let notice = (!self.notice.is_empty() || !self.info.is_empty()).then(|| {
            let (text, color) = if self.notice.is_empty() {
                (self.info.clone(), cx.theme().muted_foreground)
            } else {
                (self.notice.clone(), cx.theme().danger)
            };
            div().text_sm().text_color(color).child(text)
        });
        let page = match self.panel {
            Panel::Upload => v_flex()
                .flex_1()
                .min_h_0()
                .gap_4()
                .child(self.page_title(l("Yükle", "Upload"), None, cx))
                .child(div().id("upload-form").max_h(relative(0.65)).overflow_y_scroll().child(self.upload_page(cx)))
                .children(notice)
                .child(self.queue_section(now, cx)),
            Panel::Folders => {
                // The folder list and form can grow, so they share the space
                // with the queue instead of pushing it out of the window.
                let folders = self.folders_page(now, cx);
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .gap_4()
                    .child(self.page_title(
                        l("Klasörler", "Folders"),
                        Some(l("Klasöre eklenen videolar, yazılması bitince otomatik yüklenir.", "Videos added to a watched folder upload automatically once they finish writing.").into()),
                        cx,
                    ))
                    .child(div().id("folders").max_h(relative(0.6)).overflow_y_scroll().child(folders))
                    .children(notice)
                    .child(self.queue_section(now, cx))
            }
            Panel::Settings => v_flex()
                .flex_1()
                .min_h_0()
                .gap_4()
                .child(self.page_title(l("Ayarlar", "Settings"), None, cx))
                .children(notice)
                .child(div().id("settings").flex_1().min_h_0().overflow_y_scroll().child(self.settings_page(cx))),
            Panel::About => v_flex()
                .flex_1()
                .min_h_0()
                .gap_4()
                .child(self.page_title(l("Hakkında", "About"), None, cx))
                .children(notice)
                .child(div().id("about").flex_1().min_h_0().overflow_y_scroll().child(self.about_section(cx))),
        };

        // Pages slide in from the side of their tab and fade in.
        let dx = if self.panel.order() >= self.prev_panel.order() { 24. } else { -24. };
        let page = if self.onboarding_done {
            motion::enter(
                page.size_full(),
                SharedString::from(format!("page-{}", self.panel.order())),
                260,
                0.0,
                dx,
                0.,
                cx,
            )
        } else {
            self.onboarding(cx)
        };

        // The window has no system frame: TitleBar is the drag region and
        // draws minimize / maximize / close itself.
        let title_bar = TitleBar::new().child(
            h_flex()
                .w_full()
                .gap_4()
                .items_center()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(img(ImageSource::Image(self.logo.clone())).size(px(18.)))
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Uplech")),
                )
                .when(self.onboarding_done, |row| {
                    row.child(self.nav(cx)).child(div().flex_1()).child(self.title_actions(cx))
                }),
        );
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(title_bar)
            .child(
                v_flex()
                    .id("page")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .p_6()
                    .drag_over::<ExternalPaths>(|style, _, _, cx| style.bg(cx.theme().drop_target))
                    .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| this.on_drop(paths.paths(), cx)))
                    .child(page),
            )
    }
}

fn main() {
    application()
        .with_assets(AppAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(None, size(px(1040.), px(900.)), cx)),
                window_min_size: Some(size(px(820.), px(600.))),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| UploaderApp::new(window, cx)))
                .detach_and_log_err(cx);
        });
}
