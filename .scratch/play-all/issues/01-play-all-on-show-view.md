# 01: Play all on the show view

**What to build:** A "Play all" button next to "Download all" under the show view's episode table. It asks play-or-queue once for the whole batch, the same way PLAY on a row does: it follows the Play behaviour setting, and with Always ask it asks even when nothing is playing. If you choose Play, the first episode plays and the rest go to the front of the play queue, ahead of anything already queued. PLAY on a single episode never clears the play queue, so neither does this. If you choose Queue, every episode goes to the end of the play queue. Episodes without a playable mp3 are skipped. The episodes go in the table's default order, newest first.

Before adding the button, move the play-or-queue decision out of PLAY so PLAY and Play all share it. PLAY must behave exactly as before, and its existing tests stay green.

**Blocked by:** None (can start immediately).

**Status:** ready-for-agent

- [x] PLAY and Play all share one play-or-queue decision, and PLAY's existing tests pass unchanged
- [x] "Play all" sits next to "Download all" on the show view and only shows when the table has episodes
- [x] With Always ask, Play all asks once per click, whether or not something is playing; dismissing the dialog changes nothing
- [x] With Always play or Always queue set, Play all follows the setting without asking, the same way a share link does
- [x] Choosing Play plays the first episode and puts the rest ahead of the existing play queue, in order
- [x] Choosing Queue adds every episode to the end of the play queue, in order, without changing what's playing
- [x] Episodes without a playable mp3 are left out
- [x] Player unit tests cover Play with a non-empty queue, Queue, the single dialog, and the skipped episodes
