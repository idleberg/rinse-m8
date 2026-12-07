# 02: Stop asking Last.fm for similar artists once it needs Pro

**What to build:** Recommended shows come from Last.fm's `artist.getSimilar`, which needs Last.fm Pro on the account that owns the build's API key. Without Pro, the section already stays hidden, heading included, because the list is empty. But failures aren't cached, so every show you open calls Last.fm again. After the first error 33 from a similar-artists lookup, the app should stop calling Last.fm for similar artists until the next launch. Recommended shows stay hidden with no message. Similar artists cached earlier still give recommendations.

**Blocked by:** 01 (Show a banner the first time a love needs Last.fm Pro), which adds the "Pro required" failure this ticket reuses.

**Status:** resolved

- [x] A similar-artists reply with error 33 is recognised as "Pro required", and a unit test covers it the same way the existing unknown-artist test does
- [x] An unknown artist (error 6) still gives no similar artists without counting as a failure
- [x] After the first error 33, no further `artist.getSimilar` calls are made until the app restarts
- [x] Similar artists still in the 30-day cache keep producing recommended shows after error 33
- [x] No message or empty section appears on the show page when recommendations are unavailable
