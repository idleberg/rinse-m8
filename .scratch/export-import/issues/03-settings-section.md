# 03: Settings section

**What to build:** Both dialogs get a Settings section, as `.scratch/export-import/spec.md` describes. Export writes the preferences that make sense on another machine: the settings-store fields listed in the spec, plus the theme and appearance from `localStorage`. The download folder, the seen list and the Last.fm session stay behind. Import overwrites the current values, applies the theme and appearance at once, and runs before Favourites and Subscriptions.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] The Export dialog lists Settings, always enabled and ticked
- [ ] The exported settings hold exactly the fields the spec lists, with `appearance` `null` while it follows the system
- [ ] The Import dialog lists Settings, disabled and unticked when the file has none
- [ ] Imported settings show in the Settings view without a restart, and the theme and appearance change at once
- [ ] Keys missing from the file keep their current value, and unknown keys are ignored
- [ ] A malformed value is reported and nothing from the section is saved
- [ ] A custom theme that doesn't exist here leaves the current theme picked
- [ ] Ticked sections apply in the order Settings, Favourites, Subscriptions, and a failure keeps the sections already applied
