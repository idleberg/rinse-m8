# Export and import

Settings' Import… and Export… buttons stop being about subscriptions alone. Each opens a dialog with a checkbox per **section** of the export file: Subscriptions, Favourites and Settings. Export writes the ticked sections to one file. Import reads a file and applies the ticked sections it holds, so one person can export everything and another take only part of it.

## The file

Still today's JSON file, still `version: 1`. The new sections are added fields, which older versions ignore, so they keep importing the subscriptions. A file from an older version holds only `subscriptions`, so import offers only that section.

```json
{
	"version": 1,
	"subscriptions": [{ "slug": "…", "title": "…", "autoDownload": true }],
	"favourites": [{ "id": "…", "showSlug": "…", "…": "the cached episode" }],
	"settings": {
		"autoDownloads": "selected",
		"showOrder": "alphabetical",
		"theme": "graphix",
		"appearance": null
	}
}
```

A section left unticked on export is left out of the file, not written empty.

- **subscriptions**: each subscribed show's slug and title, plus `autoDownload: true` when the show is enabled for auto-download (the per-show flag that counts while auto-download is set to Selected shows).
- **favourites**: the loved episodes in full, as cached, in the order they were loved. FAVS lists only loved episodes found in the episode cache, so ids alone would list nothing on another machine. Loved ids missing from the cache are skipped, as FAVS skips them.
- **settings**: the preferences that make sense on another machine. These are `autoDownloads`, `groupByShow`, `keepRunning`, `unseenBadge`, `clearPlayer`, `updateInterval`, `appUpdateInterval`, `seenAfter`, `imageStyle`, `showOrder` and `playBehaviour` from the settings store, plus `theme` and `appearance` from `localStorage`. `appearance` is `null` while it follows the system.

Left out: the download folder (a path on this machine), the seen list, the Last.fm session (a credential), the play queue, play history, volume and filters.

## Export

- Export… opens an Export dialog in the confirm dialog's style, with one checkbox per section. Every section that has something to export is ticked. Subscriptions is disabled while nothing is subscribed, and Favourites while nothing is loved.
- The footer has Cancel (focused, as in the confirm dialog) and Export…, which is disabled while nothing is ticked.
- Export… then opens the save dialog with `rinse-m8.json` as the default name. Cancelling either dialog writes nothing.
- The Settings view's Export… button is no longer disabled while nothing is subscribed.

## Import

- Import… opens the file picker first, since the dialog lists what the file holds. A file that isn't JSON or has an unsupported version is reported in the error banner as today, with no dialog.
- The Import dialog has one checkbox per section, each with its count, such as "Subscriptions (12)". Sections the file holds are ticked. Sections it lacks are disabled and unticked, not hidden. Import is disabled while nothing is ticked.
- The ticked sections are applied in this order, with the slowest last. A failure is reported and stops the import, and the sections already applied stay applied.
  1. **Settings** overwrite the current values. Keys missing from the file keep their current value, and unknown keys are ignored. A malformed value fails before anything is saved. A custom theme is picked only if a custom theme with that id exists here; otherwise the current theme stays.
  2. **Favourites** are merged into the episode cache, and their ids are added to the loves after the existing ones. Nothing is sent to Last.fm.
  3. **Subscriptions** are added as today: shows already subscribed are skipped, the others are subscribed one at a time (which marks their available episodes seen), and the import stops at the first that fails. A show with `autoDownload` gets its auto-download flag.
- Import never asks for a download folder. Without one, auto-download stays inactive, as it does today.
- While an import runs, the Settings view shows "importing…" and disables both buttons, as today.

## Out of scope

- Palette entries for import or export.
- Replacing instead of adding: unsubscribing or unloving whatever the file doesn't list.
- Sending imported loves to Last.fm.
