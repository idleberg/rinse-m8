# Handoff: Last.fm Pro requirement in rinse-m8

## Background

Since 1 December 2026, Last.fm only answers API calls if the account that owns the API key has an active Last.fm Pro subscription. Without Pro, calls fail with error 33 ("Pro Required"), usually as HTTP 403. Some projects also report error 33 in an HTTP 200 body. The only methods that still work without Pro are `track.scrobble`, `track.updateNowPlaying`, `track.removeNowPlaying`, `auth.getToken`, `auth.getSession` and `auth.getMobileSession`. Since the change, creating a new API key also requires Pro.

- Announcement (posted 18 Nov 2026): https://support.last.fm/t/api-keys-will-require-pro-from-1st-december/121030
- Scrobbling exemption (posted 26 Nov 2026): https://support.last.fm/t/api-update-pro-will-not-be-required-to-use-scrobbling-methods/121188

The requirement applies to the **key owner**, not to the people using the app. The rinse-m8 key is built into release builds through `LASTFM_API_KEY` and `LASTFM_API_SECRET` in `.github/workflows/release.yml`, so the owner is the developer's own account.

## Impact on rinse-m8 (analysed, nothing changed yet)

The Last.fm calls are in `src-tauri/src/lastfm.rs`:

| Method                                     | Feature                                                                    | Without Pro |
| ------------------------------------------ | -------------------------------------------------------------------------- | ----------- |
| `auth.getToken`, `auth.getSession`         | Connect in Settings                                                        | Works       |
| `track.updateNowPlaying`, `track.scrobble` | Now playing, scrobbles                                                     | Works       |
| `track.love`                               | Love button, called from `love` in `src-tauri/src/lib.rs`                  | **Fails**   |
| `artist.getSimilar`                        | Recommended shows, called from `similar_artists` in `src-tauri/src/lib.rs` | **Fails**   |

Both failures are silent:

- `track.love` goes through `post()` in `lastfm.rs`, which maps any error other than code 9 to `Failure::Other`. `lastfm_outcome` in `lib.rs` only logs that with `eprintln!`, so the UI looks like the love worked.
- `artist.getSimilar`: `similar_artists` logs the error and returns `None`, so `get_recommended_shows` always returns an empty list. Failures aren't cached, so every lookup calls Last.fm again.

Error codes are parsed in `parse()` / `Reply::Error { error, message }` in `lastfm.rs`. Code 6 (unknown artist) and code 9 (invalid session) already have their own handling there, which is where code 33 would go too.

## Open decision (ask the user first)

1. **Owner gets Pro:** no code change; love and recommendations work again for every user.
2. **Handle error 33 in the app:** add a variant such as `Failure::ProRequired` for code 33, and hide or disable the love button and recommended shows instead of failing silently. Also skip repeated `artist.getSimilar` calls for the rest of the session, or cache the "unavailable" result.

The user hasn't chosen yet. Don't build option 2 until they confirm it.

## Related work done in other repos (for context only)

- `~/Repositories/social-scrobble`: the GitHub Action now explains error 33 with a clear message (commit `09691e3`), and the README has a Pro banner. That change isn't live yet: the `v1` tag still points at v1.0.0 (`828ff64`), because `v1.1.0` was tagged but never published as a GitHub Release, and `release.yml` only moves `v1` when a Release is published. Suggested command: `gh release create v1.2.0 --repo <owner>/social-scrobble --target main --generate-notes`.
- `~/Repositories/weekly-lastfm`: the README has a Pro banner. Its Astro and Pages steps were skipped because the old `v1` doesn't set the `message` output; publishing that release fixes this.

## User rules that apply

- Git is read-only: make the file edits and give the user the commands. Suggest commit subject lines only, never a body.
- Never create or edit `.changeset/` files.

## Suggested skills

- `ponytail`: the user works in ponytail mode (smallest change that fully solves the task).
- `tdd`: if option 2 is chosen. `lastfm.rs` already has unit tests for parsed error replies (for example `an_unknown_artist_has_no_similar_artists`); add one for code 33 the same way.
- `diagnosing-bugs`: only if the behaviour differs from the analysis above.
