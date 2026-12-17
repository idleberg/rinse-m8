# 12: Share links encode as base64url

**What to build:** Share link paths are the hex of their search params. Hex takes two characters per byte. Ticket 13 adds two more fields, which would make the median path about 150 characters. Base64url takes about 1.33 characters per byte, so with those fields the median path is 104 characters (longest 242), measured on 5,341 cached episodes. Without padding, its characters are `A–Z a–z 0–9 - _`, which chat and mail linkifiers keep whole, as they do hex.

- **Copying a link:** `shareLink` writes the same search params as today (`s`, `e`, `n`, optional `t`), as unpadded base64url instead of hex.
- **The share page and link preview** accept both forms, so links already shared still work. Try hex first, then base64url. A new link always starts with `s=`, which encodes as `cz…`. Since `z` isn't a hex digit, a new link is never mistaken for hex. Use `atob`, not `Uint8Array.fromBase64`, which is too new for some browsers; `atob` also runs in the Netlify function. A path that is neither hex nor base64url has no link.
- **The Netlify preview function's path pattern** accepts base64url characters. Static files such as `decode.js` still take priority.
- The `m8://` link the page forwards to doesn't change, so the app's link handling stays as it is.

**Release order:** deploy the share page to Netlify before the app release that copies base64url links. The current page can't read them; the new page reads every form.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [x] Copying a share link gives an unpadded base64url path that decodes to `s`, `e`, `n` and `t` as before
- [x] A base64url path or hash opens the same `m8://` link, show name and tune text as the hex link for the same params
- [x] Hex links, including the legacy `shows/…` form, decode as before
- [x] A path that is neither lowercase hex nor base64url has no link
- [x] The preview function sets `og:title` for a base64url path, and `decode.js`, `favicon.png` and the font are still served as static files
- [x] Tests: the round trip from `shareLink` to `readShare` in base64url; the existing hex fixtures still pass; malformed input gives null
