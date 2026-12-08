# 02: Player entries

**What to build:** The palette controls the player. Each entry is listed only while it applies: `Player: Pause` while playing; `Player: Play` with an episode loaded and paused; `Player: Clear Queue` with episodes in the play queue, behind the same confirm dialog as the Player tab's button; `Player: Next` when NEXT has an episode to play; `Player: Previous` with an episode loaded; `Player: Love Current Track` with an episode loaded that isn't loved yet. `Player: Enable Repeat`, `Player: Enable Single Repeat` and `Player: Disable Repeat` set repeat all, repeat one and off, leaving out the mode already set; the choice is remembered as the player bar's repeat button's is.

**Blocked by:** 01 (Palette with Tab entries)

**Status:** ready-for-agent

- [x] Pause and Play swap with the playback state, and each does what the player bar's button does
- [x] Clear Queue asks for confirmation as the Player tab does, and is left out with an empty queue
- [x] Next and Previous behave like the player bar's NEXT and PREV, repeat modes included
- [x] Love Current Track loves the loaded episode (and sends the love to Last.fm), and is left out once it's loved
- [x] The three repeat entries set the mode directly, the player bar shows it, and it outlasts a restart
- [x] No Player entry is listed when it wouldn't do anything
