# 03: Show and Play entries

**What to build:** The palette reaches shows and episodes. `Show: <show title>` opens that show's show view, for every show in the show directory and every subscribed show, each once. `Play: <show title> · <display title> · <date>` (the display title left out when there is none) is listed for every downloaded episode, and every episode of a subscribed show whose mp3 was last found online (status 200). Other shows' episodes are left out, as they would drown the rest, and so are dead episodes. A Play entry plays or queues as the Play behaviour setting says, like PLAY on an episode row.

**Blocked by:** 01 (Palette with Tab entries)

**Status:** ready-for-agent

- [x] Every show in the show directory, and every subscribed show, has one `Show:` entry that opens its show view
- [x] A subscribed show is found even before the show directory has loaded
- [x] Downloaded episodes and subscribed shows' episodes with a found mp3 have a `Play:` entry; unsubscribed shows' episodes, and ones whose mp3 is missing or not yet checked (and not downloaded), don't
- [x] A Play entry follows the Play behaviour setting: plays, queues, or asks while another episode plays
- [x] Typing part of a show title and a date narrows to that episode
