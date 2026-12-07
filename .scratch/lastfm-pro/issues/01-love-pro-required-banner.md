# 01: Show a banner the first time a love needs Last.fm Pro

**What to build:** Since 1 December 2026, Last.fm rejects `track.love` with error 33 ("Pro Required") when the account that owns the build's API key has no Last.fm Pro. Right now that failure is only logged, so loving an episode looks like it worked on Last.fm too. The app should recognise error 33 as its own failure, separate from an invalid session and other errors. The first time a love hits it after each app launch, the error banner says that loving on Last.fm needs Pro on this build's API account, and that the episode is still loved in the app. Later loves in the same launch fail silently. Nothing is stored, so after a restart the next failed love shows the banner again. Now playing and scrobbles are exempt from the Pro requirement and behave as before.

**Blocked by:** None (can start immediately).

**Status:** resolved

- [x] A Last.fm reply with error 33 is recognised as "Pro required", separately from an invalid session and other errors, and a unit test covers it the same way the existing error reply tests do
- [x] The first love that fails with error 33 after each app launch shows the error banner with a message that names Last.fm Pro and says the episode is still loved in the app
- [x] Later loves that fail with error 33 in the same launch show no banner
- [x] The episode is still stored as loved in the app whether or not the Last.fm call succeeds
- [x] Now playing and scrobbles that somehow return error 33 are only logged, as other failures are, and never show a banner or disconnect the account
