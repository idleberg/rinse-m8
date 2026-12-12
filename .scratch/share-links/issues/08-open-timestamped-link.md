# 08: Open a timestamped link

**What to build:** Opening `m8://shows/<slug>/<id>?t=<seconds>` asks "Play <show> from 1:30?" with Play and Cancel, using the existing two-answer confirm dialog. It asks only once the episode has been found and checked. Play starts the episode at that time and bypasses the Play behaviour setting. That works while idle, while another episode plays, and while this episode is already loaded, in which case the player seeks instead of reloading. A timestamped link skips the "already playing" toast. Cancel does nothing.

The backend reads `t` in its own parser next to the existing share-link parser, so that parser and its tests stay untouched. `t` must be a whole number of seconds. Anything else is ignored, so the link still plays from the start. The time travels to the frontend with the slug and id, both for a link that launches the app and for one that reaches it while it runs.

Links without `t` behave exactly as they do now. Update the glossary's **Share link** entry to mention the optional `?t=<seconds>` and that the app asks before playing from that time.

**Blocked by:** None (can start immediately). The link format is fixed, so `open 'm8://shows/<slug>/<id>?t=90'` can test it before 07 lands. The links come from 07.

**Status:** ready-for-agent

- [ ] Opening a link with `?t=90` shows the Play confirmation with the show's title and `1:30`
- [ ] Play starts the episode at 1:30, both while idle and while that episode is already loaded
- [ ] Cancel does nothing
- [ ] The same link without `?t=` still follows the Play behaviour setting
- [x] Rust tests: `?t=90` gives 90; `?t=abc`, `?t=-1` and no `t` give nothing; a link with `?t=` still parses its slug and id
- [x] The glossary's **Share link** entry mentions the optional timestamp
