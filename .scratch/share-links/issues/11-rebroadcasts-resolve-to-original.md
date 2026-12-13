# 11: Repeats share the original's link and download

**What to build:** Rinse often puts one mp3 on several episodes, each with its own id, date and time. Sometimes it flags the repeats as rebroadcasts, sometimes not. The app treats every episode as separate, which breaks share links to rebroadcasts and hides downloads of repeats.

Example from Pinch:

| id      | date             | rebroadcast | mp3                                           |
| ------- | ---------------- | ----------- | --------------------------------------------- |
| 2318769 | 2026-11-05 19:00 | false       | `https://replay.rinse.fm/swu/Pinch051126.mp3` |
| 2319855 | 2026-11-07 01:00 | true        | `https://replay.rinse.fm/swu/Pinch051126.mp3` |

Unflagged repeats from one cache: Benny V's 06:00 repeat of the 17:00 show the night before, DMX Krew's 2023-12-16 mp3 on a 2024-04-20 episode, and Benny V 2024-10-21 17:00 under two ids. In one cache of 8,447 episodes, 70 mp3s sit on more than one episode not flagged as a rebroadcast.

**Share links:** `/api/query/v1/shows/<slug>` lists every episode of the show except those flagged as rebroadcasts, back to its first (Skream from 2009). So a link with `e=2319855` is found only by an app whose cache saw the rebroadcast in the schedule feed, which covers just a few days. Anyone else gets "The shared episode can't be played." The sender's app still plays it, from its own cache. Links to unflagged repeats work, since the show endpoint lists them.

**Downloads:** `downloaded_file` looks for `<Show> - <date> <id>.mp3`. For 2319855 that's `Pinch - 2026-11-07 2319855.mp3`, so the downloaded `Pinch - 2026-11-05 2318769.mp3` is never found: the rebroadcast streams and doesn't show as downloaded. The same goes for unflagged repeats.

**Fix:** the `rebroadcast` flag can't be trusted to find the original, so go by `mp3`:

- `downloaded_file` in `rinse.rs`: when there's no file under the episode's own name, it takes the file of any cached episode with the same `mp3`. Every caller, including playback, the downloaded mark and `get_downloaded_files`, goes through it.
- `shareLink` in `episodes.ts`: a flagged rebroadcast shares the id of the earliest (by date, then time) cached episode with the same `mp3` that isn't flagged. The link keeps the rebroadcast's `t`, since the audio is the same file. Other episodes share their own id, as today, since the show endpoint lists them. A rebroadcast with no such episode cached shares its own id.

**Error message:** when the link's id isn't among the show's episodes after `refresh_show`, the banner says "Rinse doesn't list this episode, so it can't be played." It's short and names Rinse, so it's clear the episode is missing on Rinse's side, not broken in the app. Links already shared with a rebroadcast's id get this: they carry nothing that would find the original. An episode that's found but has no available mp3 keeps "The shared episode can't be played."

**Blocked by:** None (can start immediately)

**Status:** needs-triage

- [x] Sharing a flagged rebroadcast copies a link with the id of the earliest unflagged cached episode with the same `mp3`, and its `t`
- [x] Sharing a flagged rebroadcast with no such episode cached copies its own id
- [x] An episode whose `mp3` another cached episode has downloaded plays the local file and shows as downloaded
- [x] A link whose id isn't among the show's episodes shows "Rinse doesn't list this episode, so it can't be played."
- [x] `fetch_show`'s doc comment says it returns every episode not flagged as a rebroadcast, not "~30 most recent"
- [x] Tests: the shared id skips flagged episodes and picks the earliest by date, then time; a rebroadcast without an `mp3` shares its own id; `downloaded_file` finds a file saved under another episode with the same `mp3`
