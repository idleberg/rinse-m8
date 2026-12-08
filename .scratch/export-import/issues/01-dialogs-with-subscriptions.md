# 01: Export and import dialogs, with subscriptions

**What to build:** Settings' Export… and Import… open a dialog with one checkbox per section, in the confirm dialog's style, as `.scratch/export-import/spec.md` describes. This ticket builds both dialogs with the Subscriptions section only, which now also carries each show's auto-download flag. Export opens the dialog, then the save dialog (default name `rinse-m8.json`). Import opens the file picker, then the dialog listing the file's sections with their counts. The file stays at `version: 1`, so files written before this still import, and older versions still read the new files.

**Blocked by:** none

**Status:** resolved

- [x] Export… opens the Export dialog with Subscriptions ticked, or disabled while nothing is subscribed, and Cancel focused
- [x] Export is disabled while nothing is ticked, and cancelling the dialog or the save dialog writes nothing
- [x] The Settings view's Export… button is no longer disabled while nothing is subscribed
- [x] An exported subscription carries `autoDownload: true` when the show is enabled for auto-download, and nothing otherwise
- [x] An unticked section is left out of the file, not written empty
- [x] Import… opens the file picker, then the Import dialog listing Subscriptions with its count, ticked
- [x] A file that isn't JSON or has another version is reported in the error banner, with no dialog
- [x] Importing subscriptions adds the shows not yet subscribed, skips the rest, stops at the first failure and sets the auto-download flag of shows that carry it
- [x] A file written before this change imports its subscriptions
- [x] "importing…" shows and both buttons are disabled while an import runs
