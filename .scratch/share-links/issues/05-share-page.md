# 05: Share page on GitHub Pages

**What to build:** Many chat and mail apps don't turn `m8://` links into clickable links. So share links will become https links to a static page on the repo's GitHub Pages site, `https://idleberg.github.io/rinse-m8/`. The page forwards each link to the app.

The link's hash is the Base16 (lowercase hex) of the UTF-8 bytes of the `m8://` link's path, `shows/<showSlug>/<episodeId>`, with both segments URL-encoded as today. For example, `shows/hessle-audio/123` becomes `#73686f77732f686573736c652d617564696f2f313233`. Hex uses only `[0-9a-f]`, so no linkifier will cut the link at a `%`, `/` or non-ASCII character.

When the hash is valid hex, the page decodes it, builds `m8://` plus the decoded path, and tries to open that link at once. The page itself shows only two things:

- one short sentence linking to the Rinse M8 repository
- the `m8://` link to click, for someone who installs the app after first opening the page

With no hash, or a hash that isn't valid hex, only the sentence shows. The scheme is fixed to `m8://`, so a crafted hash can't become a `javascript:` link. The app's share link parser already rejects malformed paths.

Decode the hex by hand rather than with `Uint8Array.fromHex`, which is too new for some browsers.

The page follows the Graphix theme:

- background and text in the app's light and dark paper and ink colours, switched by `light-dark()`
- links in the info blue
- Space Mono

Self-host the font rather than loading it from a font CDN. Use the app's favicon.

The page is plain HTML with no build step. A GitHub Actions workflow deploys it to Pages on push to `main` when the page changes. Pin its actions by SHA, as the other workflows do.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [x] Opening the page with a valid hex hash tries to open the matching `m8://shows/…` link, and shows that link to click
- [x] With no hash, or a hash that isn't valid hex, the page shows only the sentence and no link
- [x] Colours follow the system's light or dark appearance, and the font is Space Mono, self-hosted
- [x] A workflow deploys the page to GitHub Pages (Pages must also be set to deploy from GitHub Actions in the repo settings, which is a manual step)
