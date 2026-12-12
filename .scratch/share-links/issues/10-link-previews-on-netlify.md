# 10: Link previews from a Netlify Function

**What to build:** Chat apps show the show's name in a share link's preview, not the static "Rinse M8". Their crawlers fetch the link without running JavaScript and never send the hash, so the hex moves from the hash into the path, and a Netlify Function fills in the preview tags for each link.

The share page moves to Netlify, published from `web/` as it is. A link becomes `https://<host>/<hex>`, with the same hex as 09 describes. Only the `#` becomes a `/`. "Share with M8" copies the new form. `shareLink` in `episodes.ts` builds it.

The function is a Netlify Function on Node, not an Edge Function, because those run on Deno, whose runtime loses support around October 2027. It takes a standard `Request` and returns a `Response`, so it stays portable. It answers only for a single path segment of lowercase hex, and static files keep priority (`preferStatic`), so `decode.js`, the fonts and the images are still served.

For each link, the function:

- decodes the hex with `readShare` from `web/decode.js`
- serves `web/index.html` with `og:title` set to `<n> | Rinse M8`, the show's name the app put in the link, and `og:url` set to the link. With a valid `t`, `og:description` reads "Your mate's found a tune in this show you need to hear.", as the page does.
- HTML-escapes every value it puts in the page
- serves the page unchanged, with the static tags, when the hex doesn't decode or has no `n`, as with legacy links

It fetches nothing: everything comes from the link, so previews add no traffic to Rinse. Anyone can craft a link whose preview shows any name. Escaping keeps that harmless, and signing links wouldn't help, since the app is open source and would ship the key.

The page depends only on its URL, so it's cached at Netlify's CDN with `Netlify-CDN-Cache-Control`, and a link that's shared often runs the function about once.

The share page script reads the hex from the path when there's no hash, so one page serves both forms. GitHub Pages keeps deploying `web/` unchanged, so links shared before this keep opening there, just without previews.

`og:image` stays the static social preview, since episode artwork would have to travel in the link.

**Blocked by:** None (can start immediately)

**Status:** ready-for-human

**Host:** links use `https://rinse-m8.idleberg.com/`, a custom domain on the Netlify site. Creating the site, linking it to the repo and pointing the domain at it are manual steps.

- [x] "Share with M8" copies `https://<host>/<hex>`
- [x] The share page opens the app from a path link and still from a hash link
- [x] A link's page carries `og:title` `<n> | Rinse M8`, and with a valid `t` the "tune" `og:description`
- [x] Undecodable hex, or a link without `n`, serves the static tags
- [x] The function makes no network requests
- [ ] Static files under `web/` are still served on Netlify
- [x] Tests: a name with `<`, `&` or `"` is HTML-escaped in the tags; a legacy hex and an undecodable hex give the static tags
- [x] The glossary's **Share link** entry describes the path form and the preview

## Comments

Code is done; what's left needs the Netlify site, which is a manual step. Once it's created and linked to the repo, check on the first deploy:

- Static files under `web/` are still served (`/decode.js`, `/fonts/…`, `/social-preview.png`), which depends on `preferStatic`.
- The function's path `/:hex([0-9a-f]+)` uses a URLPattern regex group. Netlify documents URLPattern syntax but only shows named groups and wildcards. If the group isn't accepted, fall back to `/:hex`: `readShare` already serves the static tags for anything that isn't hex.
- The function reads `web/index.html` relative to the working directory, and `included_files` bundles it. Check that a link's page has the show's name in `og:title`.
