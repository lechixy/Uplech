<p align="center">
  <img width="60%" alt="Uplech banner" src=".github/assets/banner.webp">
</p>

<p align="center">
  A free and open source Windows app that uploads your videos to YouTube 💖<br>
  Queue, parallel uploads, folder sync. Built with Rust and GPUI.
</p>

<p align="center">
  <strong>English</strong> • <a href="README.tr.md">Türkçe</a>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-FF3B6B?style=flat-square" alt="License: MIT"></a>
  <a href="packaging/AppxManifest.xml"><img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=flat-square" alt="Windows 10 or 11"></a>
  <a href="https://github.com/lechixy/Uplech/releases"><img src="https://img.shields.io/github/v/release/lechixy/Uplech?style=flat-square&amp;label=release" alt="Latest GitHub release"></a>
  <a href="https://github.com/lechixy/Uplech/releases"><img src="https://img.shields.io/github/downloads/lechixy/Uplech/total?style=flat-square" alt="GitHub downloads"></a>
  <a href="https://github.com/lechixy/Uplech/issues"><img src="https://img.shields.io/github/issues/lechixy/Uplech?style=flat-square" alt="Open issues"></a>
</p>

<p align="center">
  <a href="#how-to-install">Download</a> •
  <a href="#features">Features</a> •
  <a href="#screenshots">Screenshots</a> •
  <a href="#good-to-know">Good to know</a> •
  <a href="#faq">FAQ</a> •
  <a href="#contributing">Contribute</a>
</p>

<p align="center">
  <a href=".github/assets/demo.mp4"><img width="90%" alt="Uplech uploading three videos, its folder sync page, and switching from the dark to the light theme" src=".github/assets/demo.webp"></a><br>
  <sub>Click for the full video. The uploads in it are simulated.</sub>
</p>

## Why Uplech?

Uploading through the browser means keeping a tab open and hoping the connection holds. Uplech puts your videos in a queue, sends several at once, resumes the ones that were cut off, and follows each video until YouTube has finished processing it. Point it at the folder you record or export to and it uploads new videos by itself.

> [!IMPORTANT]
> **Independent, unofficial project.** Uplech uses YouTube API Services but is not affiliated with, endorsed by, or sponsored by YouTube or Google. By using it you agree to the [YouTube Terms of Service](https://www.youtube.com/t/terms).

## Features

- **Queue and parallel uploads:** add as many videos as you like and send up to 20 at once, with live speed and time left.
- **Pause and resume:** an upload that was paused, cut off, or interrupted by a restart continues where it stopped.
- **Follow the processing:** see how far YouTube is, and get a Windows notification when the video is ready.
- **Folder sync:** new videos in a watched folder upload by themselves once they have finished writing.
- **Decide what happens to the file:** after a synced upload, delete it, move it to the Recycle Bin, or keep it.
- **All the details:** title, description, visibility, category, tags, playlist, scheduled publishing, custom thumbnail, and captions.
- **Title templates:** build titles for synced videos from the file name, folder, and date.
- **Limit the speed:** leave some bandwidth for everything else.
- **Stay out of the way:** minimize to the tray and start with Windows.
- **Make it yours:** light, dark, or system theme, and reduced animations if you prefer them.
- **Choose your language:** English and Turkish, with support for following the system language.

If you like Uplech, [leave a star on GitHub](https://github.com/lechixy/Uplech) ⭐ It helps me a lot.

## Screenshots

<table>
  <tr>
    <td align="center" width="50%"><img src=".github/assets/queue.webp" alt="upload form and queue with three running uploads" width="480"><br><strong>Queue</strong></td>
    <td align="center" width="50%"><img src=".github/assets/details.webp" alt="category, tags, playlist and schedule fields" width="480"><br><strong>Video details</strong></td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src=".github/assets/folders.webp" alt="two watched folders and the add folder form" width="480"><br><strong>Folder sync</strong></td>
    <td align="center" width="50%"><img src=".github/assets/settings.webp" alt="settings page in the light theme" width="480"><br><strong>Settings, light theme</strong></td>
  </tr>
</table>

## How to install

**Requires 64-bit Windows 10 version 1809 or newer, or Windows 11.**

<p align="center">
  <a href="https://github.com/lechixy/Uplech/releases"><img src="https://img.shields.io/badge/Download-GitHub-181717?style=for-the-badge&amp;logo=github" alt="Download from GitHub Releases"></a>
</p>

### Install from GitHub

The package on GitHub is signed with the project's own certificate, which Windows does not know. You have to trust it once:

1. Download `Uplech_X.Y.Z.0_x64.msix` and `Uplech.cer` from [Releases](https://github.com/lechixy/Uplech/releases).
2. Open `Uplech.cer` and choose **Install Certificate › Local Machine › Place all certificates in the following store › Trusted People**. This needs administrator rights.
3. Open the `.msix` file and choose **Install**.

Only trust the certificate if you downloaded it from this repository: Windows will then accept every package signed with it. Later versions install from inside the app without repeating this.

### Connect your YouTube channel

Add a video. With the first upload your browser opens so you can sign in to Google; choose the account that has your YouTube channel. There is nothing else to set up.

### Build from source

You need [Rust](https://rustup.rs/) and the Visual Studio Build Tools with the C++ workload. `rust-toolchain.toml` picks the right Rust version.

```powershell
git clone https://github.com/lechixy/Uplech.git
cd Uplech
cargo run --release
```

If the linker fails with `LNK1104`, the path is too long: set `CARGO_TARGET_DIR` to a short folder such as `C:\t`. [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) (Turkish) explains the code and the MSIX package.

A build from source contains no Google client, so its welcome screens show you how to create your own for free.

## Good to know

- **Synced files are deleted permanently by default.** New folders start with **Delete permanently**, which skips the Recycle Bin. It happens only after YouTube has finished processing and only if the file has not changed. Choose another action when you add the folder, or change the default in **Settings**.
- Videos you add by hand always keep their file.
- Folder sync works while Uplech is running, the tray included. Subfolders are not scanned.
- New uploads are private unless you choose otherwise.
- YouTube gives Uplech [a daily upload allowance](https://developers.google.com/youtube/v3/determine_quota_cost) shared by everyone who uses it. When it is used up, Uplech tells you, and you can try again after midnight Pacific Time. YouTube may also limit your channel.
- Never attach `state.json` to an issue; it contains links to unfinished uploads.

## Notices & privacy

- Uplech has no server, no ads, and no analytics. Videos go straight from your computer to YouTube.
- The Google sign-in is kept in Windows Credential Manager. **Settings › Sign out** deletes it and withdraws the permission at Google. You can also withdraw it on [Google's permissions page](https://security.google.com/settings/security/permissions).
- The app asks GitHub for new releases and their notes.
- Read the full [privacy policy](PRIVACY.md). Google's own [privacy policy](https://policies.google.com/privacy) applies to what you upload.

## Contributing

Bug reports, feature requests, translations, and code contributions are welcome.

- Read the [contributing guide](.github/CONTRIBUTING.md) before opening a pull request.
- Use the [issue templates](https://github.com/lechixy/Uplech/issues/new/choose) to report a bug or suggest a feature.
- Follow the [Code of Conduct](.github/CODE_OF_CONDUCT.md) when participating.
- Report suspected vulnerabilities privately as described in the [Security Policy](.github/SECURITY.md).

## Language support

| Language | App interface | README |
| --- | --- | --- |
| English | Supported | [English](README.md) |
| Türkçe | Supported | [Türkçe](README.tr.md) |

Both languages sit side by side in the code, through `l(...)` and `t!(...)` from [src/i18n.rs](src/i18n.rs).

## FAQ

### Is it free?

Yes. The app is free and open source.

### Google says the app is not verified. Is that normal?

Google shows this until it has reviewed Uplech. Check that the name on the page is **Uplech** and that you installed the app from this repository or the Microsoft Store. If you would rather wait, come back after the review.

### Does Uplech see my password?

No. You sign in on Google's page in your own browser. Uplech receives only a token that lets it upload and manage videos.

### What happens if my connection drops or I close the app?

Uplech retries on its own. If it was closed, the upload waits in the queue as paused; **Resume** continues where it stopped.

### Can it upload while my computer is off?

No. There is no server, so your computer and Uplech have to be running.

### Which video formats work?

The ones YouTube accepts. Uplech sends the file as it is and does not convert it.

### Do my settings survive a reinstall?

Yes. Settings and folders are backed up to `%USERPROFILE%\.uplech` and restored. Delete that folder too if you want everything gone.

## Dependencies

| Project | Used for |
| --- | --- |
| [GPUI Kit](https://crates.io/crates/gpui-kit) & [GPUI](https://www.gpui.rs/) | Native, GPU-drawn interface |
| [reqwest](https://github.com/seanmonstar/reqwest) & [rustls](https://github.com/rustls/rustls) | Uploads and API requests |
| [serde](https://serde.rs/) | Settings, queue, and API data |
| [windows-rs](https://github.com/microsoft/windows-rs) | Tray, notifications, Credential Manager, and startup |
| [Lucide](https://lucide.dev/) | Icons |

Uploads use the [YouTube Data API](https://developers.google.com/youtube/v3). For exact versions, see [Cargo.toml](Cargo.toml). Dependencies retain their respective licenses.

## License

Uplech is available under the [MIT License](LICENSE).
