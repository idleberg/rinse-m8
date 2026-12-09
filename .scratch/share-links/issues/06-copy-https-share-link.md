# 06: Share with M8 copies the https link

**What to build:** The flyout's "Share with M8" copies `https://idleberg.github.io/rinse-m8/#<hex>` instead of the `m8://` link. `<hex>` is the Base16 of the same `shows/<showSlug>/<episodeId>` path as before, encoded as 05 describes. The link can now be clicked in apps that don't recognise custom schemes, and the share page forwards it to the app. The app still only receives `m8://` links, so the backend's link handling doesn't change. Update the glossary's **Share link** entry: the share link is now the https link, and the page forwards it to `m8://shows/<showSlug>/<episodeId>`.

**Blocked by:** 05: Share page on GitHub Pages. Until the page is live, a copied link leads nowhere.

**Status:** ready-for-agent

- [x] "Share with M8" copies an https link to the share page, with a hex hash
- [x] A test checks that the hash contains only `[0-9a-f]`, and that decoding it gives back the URL-encoded path the backend's existing tests parse
- [x] The glossary's **Share link** entry describes the https link and its forwarding to `m8://`
