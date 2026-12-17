# 13: Fine print links to the episode on its station

**What to build:** The share page's fine print points only to Rinse M8. It should also give anyone without the app a way to listen in the browser:

> Link not working? Get [Rinse M8]! Alternatively, you can listen on [Kool FM].

The brackets are links. The first goes to the GitHub repo, as today. The second goes to the episode's page on rinse.fm, the same page `webPage` opens in the app.

The page has nowhere to look anything up, so the link has to carry what this sentence needs. Two optional search params are added:

- **`p`: the episode's slug on rinse.fm.** It can't be derived from the show slug. `pariah` has `pariah-presents-voam-03-07-2025-2200`, and `chris-intaface` has `playlist-07-01-2025-0300-4-2-2-3`. For a flagged rebroadcast it's the slug of the original that `shareLink` already picks. Older cache entries have no slug, so `p` is left out.
- **`r`: the station name**, used as the link text. It's set only when the episode's station is one of `stations` (Rinse FM, Rinse FR, Kool FM, SWU FM). The cache also has values like `drumsheds-room-y`, and those get no `r`.

`s`, `e`, `n` and `t` stay as they are. The app still finds the episode by `e`, and the `m8://` link doesn't change.

**On the page:**

- With `p`, the second link goes to `https://www.rinse.fm/episodes/<p>`. Without it, the link goes to `https://www.rinse.fm/shows/<s>`, the same fallback `webPage` uses. Both parts are URL-encoded.
- With `r`, the link text is the station name. Without it, the text is "rinse.fm".
- A legacy `shows/…` link carries no show name or station, so the page leaves out the "Alternatively…" sentence.

Links shared before this change have neither `p` nor `r`, so they link to the show's page on rinse.fm and say "rinse.fm".

**Blocked by:** 12 (Share links encode as base64url)

**Status:** ready-for-agent

- [ ] Sharing an episode with a slug copies a link carrying `p`, and a rebroadcast's link carries the original's slug
- [ ] Sharing an episode on one of `stations` copies a link carrying `r`, and any other station gives no `r`
- [ ] The fine print reads "Link not working? Get [Rinse M8]! Alternatively, you can listen on [<station>]." with both links working
- [ ] Without `p` the second link goes to the show's page, and without `r` its text is "rinse.fm"
- [ ] A legacy `shows/…` link shows only the first sentence
- [ ] Tests: `readShare` returns the episode page and the station; the show page and "rinse.fm" fallbacks; nothing extra for a legacy link; `shareLink` sets `p` and `r` only when they apply
