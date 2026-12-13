# 01: Connect a Bluesky account in Settings

**What to build:** A new Accounts section in Settings, after Playback. The Last.fm row moves there from Playback, unchanged, and still shows only in builds that have a Last.fm API key. Below it is a new Bluesky row, which always shows, so the section is never empty. While disconnected, it has a handle field, an app-password field and a Connect button. It also links to Bluesky's app-password page (`https://bsky.app/settings/app-passwords`), so users know to create an app password instead of using their main password.

Connect checks the details with Bluesky's `com.atproto.server.createSession` on `bsky.social`. Wrong details show the usual error banner. Right ones are saved in the OS keychain, in a `bluesky` entry, using the keychain helper from `keychain-credentials` ticket 01. Only the Rust side touches the entry, so the password never reaches the webview. The webview only learns the handle. The row then shows "connected as @handle" and a Disconnect button, which asks for confirmation the way Last.fm's does. The connection survives a restart.

The app keeps the app password, not Bluesky's tokens, so the connection never runs out. It costs one `createSession` per love (ticket 02), and Bluesky's limit of 300 a day is far above normal use. Accounts hosted somewhere other than `bsky.social` are not supported yet.

Atproto OAuth was considered and not used. A desktop app counts as a public client, which needs a public client-metadata file hosted on a domain you control, a reverse-domain link scheme, DPoP and PAR, and a fresh login every 2 weeks.

**Blocked by:** `keychain-credentials` 01 (Keep the Last.fm session in the OS keychain)

**Status:** ready-for-agent

- [x] Settings has an Accounts section after Playback, with the Last.fm row (moved from Playback) and the Bluesky row
- [ ] Filtering settings still finds both rows
- [x] Connecting with a valid handle and app password shows "connected as @handle"
- [x] Connecting with a wrong app password shows an error and stays disconnected
- [ ] After a restart, the row still shows the connected handle
- [x] Disconnect asks for confirmation, then forgets the stored account
- [x] The app password never reaches the webview: no command returns it
- [x] The app password is kept in the keychain and appears in no store file
