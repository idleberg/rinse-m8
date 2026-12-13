# 02: Loving an episode posts to Bluesky

**What to build:** While a Bluesky account is connected, loving an episode posts it to Bluesky. Unloving posts nothing, the same as Last.fm, which never receives unloves.

The post's text is the episode's track title, built the same way as for Last.fm, which reuses its whitespace cleanup. The post has an external link card (`app.bsky.embed.external`) to the episode's rinse.fm page: `https://www.rinse.fm/episodes/<slug>`, or `https://www.rinse.fm/shows/<showSlug>` when the episode has no slug. That is the same rule as the frontend's episode web-page helper. A link card is used instead of a URL in the text, so there are no facet byte offsets to compute. Each love signs in with the stored app password (`createSession`) and then calls `com.atproto.repo.createRecord` for an `app.bsky.feed.post` in the account's repo.

03 replaces the text and the link card.

The Bluesky post must not affect Last.fm. Last.fm loves, and the once-per-launch Last.fm Pro warning, work as before whether Bluesky is connected or not. If Bluesky rejects the stored login, for example because the app password was revoked, the app forgets the account and tells the frontend, and the Settings row flips to disconnected (like `lastfm-disconnected`). Other failures, such as being offline, are only logged and never shown, and a failed post isn't retried.

**Blocked by:** 01 (Connect a Bluesky account in Settings)

**Status:** ready-for-agent

- [ ] Loving an episode while connected posts it (text and card as in 03)
- [x] Unloving posts nothing
- [x] Loving while disconnected sends nothing to Bluesky, and Last.fm behaves as before
- [ ] After revoking the app password, the next love flips the Settings row to disconnected
- [x] A Rust unit test covers the post record: text, `$type`, and the link card's URL for an episode with a slug and one without
