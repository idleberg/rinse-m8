# Privacy Policy

_Last updated: 1 January 2027. Applies to Rinse M8 0.32 and later._

Rinse M8 is a desktop app without user accounts, analytics, advertising or crash reporting. Your data stays on your computer, except for what this page lists under [What the app sends](#what-the-app-sends). The developer doesn't receive it.

## What the app stores on your computer

- **Library:** the shows you subscribe to, the episodes you love, and which episodes you have seen
- **Playback:** the last played episode and its position, the play queue, play counts, and a play history of up to 500 episodes
- **Downloads:** the download queue, a record of previous downloads, and the downloaded files
- **Settings:** your preferences, including the download folder
- **Cache:** show and episode details, artwork, and similar artists from Last.fm
- **Credentials:** only if you connect an account, your Last.fm user name and session key, or your Bluesky handle and app password

## What the app sends

Like any internet connection, each of these requests shows your IP address to the service that receives it. That service's own privacy policy covers what it does with the data.

### Always

| Service                     | Purpose                                       | Data sent                                                                          |
| --------------------------- | --------------------------------------------- | ---------------------------------------------------------------------------------- |
| Rinse (`rinse.fm`)          | Schedule, show details, streams and downloads | The shows and episodes requested, including regular updates for your subscriptions |
| Amazon S3 (`amazonaws.com`) | Artwork, which Rinse hosts there              | The images requested                                                               |
| GitHub (`github.com`)       | App updates                                   | The request for the latest version and its download                                |

On Windows, the installer also downloads Microsoft WebView2 from Microsoft if your computer doesn't have it.

### Only if you connect Last.fm

You connect by approving the app on the Last.fm website, so the app never sees your Last.fm password. While you're connected, it sends:

- the station, title, date and length of the episode you're playing
- the same details with the time you started listening, once you have heard enough of the episode to scrobble it
- the station, title and date of episodes you love
- show titles, to look up similar artists for recommendations

Depending on your Last.fm privacy settings, your scrobbles and loved tracks may be public.

### Only if you connect Bluesky

The app sends your handle and app password to `bsky.social` to sign in when you connect and each time it posts. While you're connected, loving an episode publishes a **public post** on your account with the episode's title, station, artwork and a share link.

### Only if you use share links

A share link contains the show, the episode and, if you choose, a time in it. It doesn't contain anything about you. Opening one loads a page from `rinse-m8.idleberg.com`, which is hosted by Netlify. The page has no analytics and sets no cookies, but Netlify may log requests, including IP addresses.

## How your data is protected

- The app connects to all of these services over HTTPS.
- Credentials are kept in your operating system's credential store, such as the macOS Keychain or Windows Credential Manager. Versions before 0.32 kept the Last.fm session in an unencrypted file. Newer versions move it to the credential store.
- App updates are signed, and the app checks the signature before it installs them.
- Other local data isn't encrypted. Anyone with access to your user account on the computer can read it.

## How long data is kept, and how to delete it

Local data is kept until you delete it. The play history drops its oldest entries after 500 episodes.

- **Last.fm and Bluesky:** choose Disconnect in Settings to delete the stored credentials. You can also revoke access in your Last.fm settings, or delete the app password in your Bluesky settings.
- **Scrobbles, loved tracks and posts:** delete these on Last.fm or Bluesky. Removing a love in the app doesn't remove it there.
- **Play history:** remove single episodes or clear all of it in the app.
- **Artwork:** clear the image cache in Settings.
- **Everything else:** quit the app and delete its folders:

| System  | Folders                                                                                                                                      |
| ------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| Windows | `%APPDATA%\com.idleberg.rinse-m8` and `%LOCALAPPDATA%\com.idleberg.rinse-m8`                                                                 |
| macOS   | `~/Library/Application Support/com.idleberg.rinse-m8`, `~/Library/Caches/com.idleberg.rinse-m8` and `~/Library/WebKit/com.idleberg.rinse-m8` |
| Linux   | `~/.local/share/com.idleberg.rinse-m8`, `~/.cache/com.idleberg.rinse-m8` and `~/.config/com.idleberg.rinse-m8`                               |

If you used a version before 0.15, also delete the folders named `org.idleberg.rinse-m8` in the same places. They are left over from those versions and may contain an old, unencrypted Last.fm session.

Uninstalling the app doesn't delete stored credentials, so **disconnect your accounts first**. On Windows, the uninstaller deletes the folders above only if you select the option to delete app data. Downloaded episodes always stay in your download folder until you delete them.

## Your choices

- Connecting Last.fm or Bluesky is optional. Both are off until you connect them, and you can disconnect at any time.
- Automatic downloads are off by default.
- You can change how often the app checks for new episodes and app updates in Settings.
- You can export your subscriptions, favourites and settings to a file. The file doesn't contain credentials.

## Changes and contact

Changes to this policy are published on this page, and earlier versions are in the [file's history](https://github.com/idleberg/rinse-m8/commits/main/PRIVACY.md).

If you have a question, [open an issue](https://github.com/idleberg/rinse-m8/issues). Issues are public, so don't include personal information.
