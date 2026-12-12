# 01: Connect a Bluesky account in Settings

**What to build:** A Bluesky row in Settings, next to the Last.fm row. While disconnected, it has a handle field, an app-password field and a Connect button. It also links to Bluesky's app-password page (`https://bsky.app/settings/app-passwords`), so users know to create an app password instead of using their main password.

Connect checks the details with Bluesky's `com.atproto.server.createSession` on `bsky.social`. Wrong details show the usual error banner. Right ones are saved in the app's own store file, on the Rust side only, the way the Last.fm session is kept, so the password never reaches the webview. The webview only learns the handle. The row then shows "connected as @handle" and a Disconnect button, which asks for confirmation the way Last.fm's does. The connection survives a restart.

The app keeps the app password, not Bluesky's tokens, so the connection never runs out. It costs one `createSession` per love (ticket 02), and Bluesky's limit of 300 a day is far above normal use. Accounts hosted somewhere other than `bsky.social` are not supported yet.

Atproto OAuth was considered and not used. A desktop app counts as a public client, which needs a public client-metadata file hosted on a domain you control, a reverse-domain link scheme, DPoP and PAR, and a fresh login every 2 weeks.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Connecting with a valid handle and app password shows "connected as @handle"
- [ ] Connecting with a wrong app password shows an error and stays disconnected
- [ ] After a restart, the row still shows the connected handle
- [ ] Disconnect asks for confirmation, then forgets the stored account
- [ ] The app password never reaches the webview: no command returns it
