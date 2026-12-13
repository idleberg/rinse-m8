# 03: Loves post a heart, the title and a station tag, with a card to the share link

**What to build:** A love posted to Bluesky points people to Rinse M8, not rinse.fm. The post reads `♥ <track title> #<Station>`, for example `♥ Hodge w/ Batu - 30 October 2026 #RinseFM`, and its link card goes to the episode's share link, the same link "Share with M8" copies. A rebroadcast's card names its original. The card's title is the track title.

The station tag is the episode's station name with whitespace removed: `#RinseFM`, `#RinseFR`, `#KoolFM`, `#SWUFM`. Bluesky only makes a hashtag clickable through a `app.bsky.richtext.facet#tag` facet. The tag comes last in the text, so its byte range runs from the `#` to the end of the text, counted in UTF-8 bytes. An episode with no station gets no tag and no facets.

The frontend builds the share link, since it holds the cache that resolves rebroadcasts, and passes it along with the love. Last.fm ignores it. Everything else from 02 stays as it is: signing in on each love, a rejected login disconnecting the account, and other failures only being logged.

**Blocked by:** 02 (Loving an episode posts to Bluesky). Its code is already in, so this can start now.

**Status:** ready-for-agent

- [ ] Loving an episode while connected posts `♥ <title> #<Station>` with a link card to its share link
- [ ] The station tag is clickable on Bluesky
- [ ] A rebroadcast's card links to its original's share link
- [x] Tests: the post record has the text, a tag facet whose byte range slices out `#RinseFM`, and the card's URL as passed; an episode with no station has no facets
