# 01: Name downloads by episode id

**What to build:** `file_name` returns `<Show> - <YYYY-MM-DD> <id>.mp3`, as `.scratch/download-names/spec.md` describes, so two episodes of one show on the same day no longer share a file. `part_path`, `download` and `downloaded_file` all go through `file_name`, so they follow it. `downloaded_file` looks for the new name only. Existing downloads are found again by 02's rename, so ship both in one release.

**Blocked by:** none

**Status:** ready-for-agent

- [x] `file_name` gives `<Show> - <YYYY-MM-DD> <id>.mp3`, the show part still cleaned by `show_folder`
- [x] A partial download is `<Show> - <YYYY-MM-DD> <id>.mp3.part`
- [x] A test with the two "Rinse France Guest Show" episodes of 2026-10-29 in `tests/fixtures/schedule.json` (ids 2318258 and 2318260): with one downloaded, `downloaded_file` finds it for that episode and finds nothing for the other
- [x] The existing `file_name` and `downloaded_file` tests expect the new name
- [x] `cargo test` passes
