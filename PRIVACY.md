# Uplech Privacy Policy

**English** • [Türkçe](PRIVACY.tr.md)

Effective December 28, 2026

Uplech is a Windows app that uploads videos from your computer to your YouTube channel. It is developed by [lechixy](https://github.com/lechixy). This policy covers the app, whether you installed it from GitHub or from the Microsoft Store.

## In short

Uplech has no server, no ads, and no analytics. The developer cannot see your videos, your account, or your sign-in. The app talks to Google and YouTube to do its job and to GitHub to look for new releases.

## YouTube API Services

Uplech uses [YouTube API Services](https://developers.google.com/youtube). By using Uplech you agree to be bound by the [YouTube Terms of Service](https://www.youtube.com/t/terms). Google handles the data it receives under the [Google Privacy Policy](http://www.google.com/policies/privacy).

## What the app accesses and why

| Data | Why | Where it is kept |
| --- | --- | --- |
| Videos, thumbnails, and captions you choose, and new videos in folders you watch | To upload them to YouTube | On your computer; uploaded to YouTube |
| Titles, descriptions, tags, and other video details | To publish them with your video | On your computer; sent to YouTube |
| Google sign-in tokens | To upload on your behalf | Windows Credential Manager |
| Processing status, thumbnails, and links of your uploads, and the names of your playlists | To show progress and let you choose a playlist | On your computer |
| Settings and the list of watched folders | To remember your choices | On your computer |

You sign in on Google's page in your own browser. Uplech never sees your password.

The app asks Google for these permissions:

- `youtube.upload`: upload videos and set their thumbnails
- `youtube.readonly`: read the processing status of your uploads and your playlists
- `youtube.force-ssl`: add videos to a playlist and upload captions

Uplech's use and transfer of information received from Google APIs to any other app adheres to the [Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy), including the Limited Use requirements.

## Who receives data

- **Google and YouTube** receive your videos, their details, and the sign-in requests.
- **The developer** sees only totals in Google Cloud, such as how many requests Uplech made on a day and how many failed. These totals do not show who made them or which videos they were about.
- **GitHub** receives a request shortly after the app starts, when you check for updates, and when you download one. Like any web request it contains your IP address, plus the app's name and version. See the [GitHub Privacy Statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement).

If you build Uplech from source, you use a Google client of your own. Its file stays on your computer, and the totals appear in your own Google project.

Uplech does not sell your data or share it with anyone else. It stores no cookies. If you installed it from the Microsoft Store, Microsoft handles store data under its own privacy statement.

## How data is protected

Connections to Google and GitHub are encrypted with TLS. Sign-in tokens are kept in Windows Credential Manager. Other app data is stored in your Windows user profile and is not encrypted by Uplech; anyone who can use your Windows account can read it.

## How long it is kept and how to delete it

Data stays on your computer until you delete it.

- **Settings › Sign out** deletes the sign-in tokens and playlist names from your computer and withdraws the permission at Google. If an older YtUploader installation still shares the sign-in, the permission at Google is left in place so that app keeps working; remove it on Google's page below.
- You can withdraw the permission at any time on [Google's security settings page](https://security.google.com/settings/security/permissions).
- **Remove** in the queue deletes a video's entry from Uplech. It does not delete the video from YouTube; do that in YouTube Studio.
- Uninstalling the app keeps a settings backup in `%USERPROFILE%\.uplech` so that a reinstall can restore it. To delete everything, sign out, uninstall, and delete that folder. If you ran Uplech without the installer, also delete `%APPDATA%\Uplech`.

## Children

Uplech is not directed at children. Using it requires a Google account that may upload to YouTube.

## Changes

Changes to this policy are published on this page with a new date. The [history](https://github.com/lechixy/Uplech/commits/main/PRIVACY.md) of the file shows every version.

## Contact

Open an [issue](https://github.com/lechixy/Uplech/issues) for questions about privacy. Issues are public, so leave out personal information; ask for a private channel if you need one.
