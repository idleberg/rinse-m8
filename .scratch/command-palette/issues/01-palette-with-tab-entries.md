# 01: Palette with Tab entries

**What to build:** A command palette like band-m8's, without scope prefixes or the Tab-to-actions step: every entry is a single action found by fuzzy matching on its text alone, with `nucleo-matcher-wasm`. ⇧⌘P on macOS, Ctrl+Shift+P elsewhere, opens it (as in VS Code and other TextMate descendants), but not while another dialog is open; ⌘K stays the page filter. Matched characters are marked, the arrow keys move through the results, Enter or a click runs one, Esc closes. With the field empty, the entries picked recently come first; the entry last picked for the same input ranks first. Both outlast a restart. Picking closes the palette before the action runs, so a confirm dialog or a new page gets focus. The first entries are the tabs: `Tab: My Shows`, `Tab: Player`, `Tab: Schedule`, `Tab: Shows`, `Tab: Downloads`, `Tab: Favs`, `Tab: Settings`, sharing the tab bar's list rather than repeating it.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Before anything else: `bun test` can import `nucleo-matcher-wasm` (its ESM build imports a `.wasm` file); if it can't, a workaround is in place
- [x] `nucleo-matcher-wasm` is a dependency, pinned as in band-m8
- [x] The Vite config excludes `nucleo-matcher-wasm` from dependency pre-bundling (`optimizeDeps.exclude`), with band-m8's comment on why: pre-bundling copies wasm-bindgen's glue while the `.wasm` keeps importing the original, so the instance it calls back into is never initialised and the app fails to start
- [x] ⇧⌘P / Ctrl+Shift+P opens the palette; it doesn't open over another dialog
- [x] Each `Tab:` entry opens its tab, and the tab bar and palette share one list of tabs
- [x] Fuzzy matching finds entries by their text and marks the matched characters
- [x] With an empty field, recent picks come first (at most 10, newest first, each once), divided from the rest
- [x] The entry last picked for the same input ranks first, after a restart too
- [x] Unit tests cover matching, marks, the recent picks and learned picks
- [x] Keyboard and screen reader behaviour match band-m8's palette (combobox with active descendant, result count announced)
