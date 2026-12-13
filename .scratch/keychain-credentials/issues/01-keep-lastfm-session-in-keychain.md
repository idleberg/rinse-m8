# 01: Keep the Last.fm session in the OS keychain

**What to build:** The Last.fm session moves out of the app's store file and into the OS keychain, in one entry per service: service `com.idleberg.rinse-m8`, account `lastfm`. Band M8 does the same with the `keyring` crate. Connecting saves the session there, Disconnect deletes the entry (an entry that's already gone counts as deleted), and scrobbles, "Scrobbling now" and loves read the session from it. The keychain code is a small helper that ticket 01 of `bluesky-loves` reuses for its own `bluesky` entry.

Users who are already connected stay connected. On the first launch after the update, a session found in the old store file is written to the keychain and then removed from the file. If the keychain write fails, the session stays in the file and the move is tried again on the next launch, so the user is never silently disconnected.

This is done because a store file is plain JSON. Any process running as the user can read it, and so can the webview, since `store:default` can't be limited to particular files. A macOS keychain entry is tied to the app's signature, and the webview can't reach it because no command returns it.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [x] Connecting to Last.fm saves the session in the keychain, and no store file holds it
- [ ] After a restart, the Last.fm row still shows the connected user, and scrobbles and loves still work
- [x] Disconnect deletes the keychain entry, and disconnecting when there's no entry doesn't fail
- [ ] A session in the old store file is moved to the keychain on launch and removed from the file, and the user stays connected
- [x] If the keychain write fails during the move, the session stays in the file
- [x] No command returns the session key to the webview
