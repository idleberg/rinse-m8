# 14: Share links carry a v1/ version segment

**What to build:** Since ticket 12, a share link is a bare `/<base64url>` path. The page tells it apart from older hex links by sniffing: hex is tried first, and a new link starts `cz…`, which isn't hex. That works, but it's implicit, and the next change to the format would need another sniff. With a version segment, the path says which form it is:

- `/v1/<base64url>`: links copied from now on, carrying the search params of tickets 12 and 13
- `/<hex>` and `#<hex>`: every link shared before, read as today
- a later breaking change becomes `/v2/…`

- **Copying a link:** `shareLink` writes `https://rinse-m8.idleberg.com/v1/<base64url>`. The search params don't change.
- **The share page and link preview** read base64url only after `/v1/`, and hex only without a version. The sniffing goes. A bare `/<base64url>` path was never released, since tickets 12 and 13 shipped in no tag, so it has no link. Neither does an unknown version such as `/v2/…`, or base64url in a hash: GitHub Pages links only ever carried hex.
- **The Netlify preview function** runs for a hex path and for a `/v1/` base64url path. Static files such as `decode.js` still take priority.
- **The glossary's "share link" entry** names the `/v1/<base64url>` form.
- The `m8://` link the page forwards to doesn't change, so the app's link handling stays as it is.

**Release order:** as in ticket 12, deploy the share page to Netlify before the app release that copies `/v1/` links.

**Blocked by:** 12 (Share links encode as base64url), 13 (Fine print links to the episode on its station)

**Status:** ready-for-agent

- [x] Copying a share link gives `/v1/` followed by unpadded base64url that decodes to the same search params as before
- [x] A `/v1/` link opens the same `m8://` link, show name, tune text and fine print as before
- [x] Hex links, in a path or a hash and including the legacy `shows/…` form, open as before
- [x] A bare base64url path, base64url in a hash, and an unknown version such as `/v2/…` have no link
- [x] The preview function sets `og:title` for a `/v1/` path and for a hex path, doesn't run for a bare base64url or `/v2/` path, and leaves `decode.js`, `favicon.png` and the font as static files
- [x] The glossary's "share link" entry names the `/v1/<base64url>` form
- [x] Tests: the round trip from `shareLink` to `readShare` through `/v1/`; the existing hex fixtures still pass; the unversioned and unknown-version base64url cases give null; the function's path patterns
