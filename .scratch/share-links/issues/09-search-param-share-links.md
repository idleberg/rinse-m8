# 09: Search-param share links

**What to build:** The share link's hash becomes the Base16 of a URLSearchParams string instead of a path. The hex encoding stays as 05 describes. Every param name is a single letter, because hex doubles each character:

- `s`: the show slug, as in today's path
- `e`: the episode id, as in today's path
- `n`: the show's name as written, not a slug
- `t`: optional, whole seconds, as on YouTube

For example, `s=hessle-audio&e=123&n=Hessle+Audio` becomes `#733d686573736c652d617564696f26653d313233266e3d486573736c652b417564696f`. Build the string with URLSearchParams, so a name with `&`, `+` or non-ASCII survives. "Share with M8" copies the new form. The link builder takes optional seconds for `t`, which 07 uses.

The share page tells the two forms apart after decoding the hex:

- A decoded string starting with `shows/` is a legacy path. It's handled exactly as today, so links shared before this keep working.
- Anything else is parsed as search params. `s` and `e` are required, otherwise the page shows only the "nothing here" sentence. The page builds `m8://shows/<s>/<e>`, URL-encoding both again as today. It adds `?t=<n>` only when `t` is a whole, non-negative number, and drops any other `t`. The scheme stays fixed to `m8://`. `n` never reaches the app.

The app keeps receiving `m8://shows/<showSlug>/<episodeId>`, so its parser doesn't change here. 08 adds reading `t`.

On the share page:

- With an `n`, the tab title reads `<show name> | Rinse M8`. Without one, as with legacy links, it stays "Rinse M8". Set it as text, never as HTML.
- With a valid `t`, the first sentence reads "Your mate's found a tune in this show you need to hear." instead of "Your mate's put you onto a show." The note and the link stay the same.
- The heading stays as it is for now.

Link previews in chat apps keep the static "Rinse M8" title, because browsers never send the hash to the server.

Update the glossary's **Share link** entry: the hash encodes search params, the share page forwards them to `m8://shows/<showSlug>/<episodeId>`, and old path hashes still open.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] "Share with M8" copies a link whose hash decodes to `s=…&e=…&n=…`
- [x] The share page forwards a new-form link to `m8://shows/<slug>/<id>`, URL-encoded as today, and its tab reads `<show name> | Rinse M8`
- [x] With `t=90`, the forward link ends in `?t=90` and the page shows the "tune" sentence. With `t=abc` or `t=-1`, the forward link has no `t` and the page shows "put you onto a show".
- [x] Legacy path hashes still decode to the same `m8://` link, and the existing share page tests pass unchanged
- [x] Tests: an encode/decode round trip with a slug or id containing `%`, `/` or non-ASCII and a name containing `&`, `+`, `<` or spaces; a missing `s` or `e` gives no link; a crafted payload can't change the scheme
- [x] The glossary's **Share link** entry is updated

## Comments

One existing share page test changed: `keeps the m8:// scheme whatever the hash decodes to` expected `m8://javascript:alert(1)` for a decoded `javascript:alert(1)`. Under "anything else is parsed as search params" with `s` and `e` required, that payload now gives no link. The test now asserts that, plus a crafted `s=javascript:alert(1)&e=../../x` staying under `m8://shows/`. The other legacy tests pass unchanged.
