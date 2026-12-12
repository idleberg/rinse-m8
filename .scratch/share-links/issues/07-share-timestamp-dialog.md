# 07: Share a timestamp from the main player's episode

**What to build:** "Share with M8" on the episode loaded in the main player, playing or paused, opens a share dialog instead of copying at once. Every other episode's flyout copies the link right away, as it does now.

The dialog has a "Share timestamp" checkbox. When it's ticked, the dialog shows controls that drive the main player. There's no separate preview audio.

- play/pause, with the player bar's icons
- a seekbar bound to the player's current time, styled like the player bar's. Move the seek styles into the global stylesheet rather than copying them.
- −10s and +10s, clamped to the episode's length
- a time field that shows the current time while it isn't focused. A typed `h:mm:ss`, `m:ss` or `s` seeks there on change. An invalid value reverts. Parsing it needs a `parseTime`, the inverse of the existing `formatTime`.

The footer has Cancel and Copy link. Copy link copies the https share link, shows the existing "Link copied to clipboard" toast and closes the dialog. When the box is ticked, the link's search params get `t=<whole seconds>`, for example `s=hessle-audio&e=123&n=Hessle+Audio&t=90`, through 09's link builder. Reuse the flyout's copy-and-toast instead of writing a second one. Focus goes back to the flyout trigger when the dialog closes.

Build the dialog as a native `<dialog>` mounted once in the layout and opened through a module-level function, the way What's New is. Its header, body and footer follow the existing dialogs.

The share page already forwards `t` and shows the "tune" sentence for it (09), so this ticket doesn't touch the page.

**Blocked by:** 09: Search-param share links. It adds the link format that carries `t`.

**Status:** ready-for-agent

- [x] "Share with M8" on the main player's episode opens the dialog, and other episodes still copy at once
- [x] With the box ticked, play/pause, the seekbar, −10s/+10s and the time field move the main player
- [x] Copy link with the box ticked copies a link whose hash decodes to `s=<slug>&e=<id>&n=<show name>&t=<seconds>`, and without it the same link as the flyout
- [x] Tests cover `parseTime` (valid forms and invalid input) and the decoded `t` param
