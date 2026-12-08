# 04: Settings entries for menus and on/off

**What to build:** The palette changes settings that have a fixed set of values, listing each value that isn't the current one, e.g. `Settings: Image Style: Dithered` or `Settings: Group by Show: On`. Covered: Image style, "My Shows" order, Automatic downloads, Play behaviour, Theme (built-in and custom themes), Appearance (Light, System, Dark), and the on/off settings Window (keep running in menu bar), Dock icon (unseen badge), Group by show and When finished (empty the player). The numeric menus (show updates, app updates, seen after) are left out. A change from the palette saves exactly as the Settings view's control does, and the Settings view shows it. Settings and the palette share the menus' values and labels rather than each keeping a copy; Appearance becomes shared state rather than living only inside its toggle.

**Blocked by:** 01 (Palette with Tab entries)

**Status:** ready-for-agent

- [x] Each covered setting lists an entry per value except the current one, labelled as in the Settings view
- [x] Picking one saves it as the Settings view does, and the Settings view reflects it
- [x] Theme entries include custom themes, and picking one applies it as the Theme menu does
- [x] Appearance entries switch Light, System and Dark, title bar included, and the Settings toggle stays in step
- [x] Settings and the palette take the menus' values and labels from one place
- [x] The numeric settings have no entries
