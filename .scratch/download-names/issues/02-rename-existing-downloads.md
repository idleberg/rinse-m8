# 02: Rename existing downloads at startup

**What to build:** At startup, before any window opens, rename downloads and partial downloads that have the old `<Show> - <YYYY-MM-DD>` name to 01's name, following the rules in `.scratch/download-names/spec.md`. Put the logic in a function in `rinse.rs` that takes the download folder, the cached episodes and the queue's `downloaded` list, so it can be tested with a temp folder. Call it from `setup` in `lib.rs` after `migrate_store_files`, and log failures with `eprintln!` like that function does, without stopping the start. Do nothing while no download folder is set.

**Blocked by:** 01

**Status:** ready-for-agent

- [x] The download folder and each show folder directly inside it are walked, and nothing deeper
- [x] A `.mp3` or `.mp3.part` whose old name belongs to one cached episode is renamed to that episode's new name, in the same folder
- [x] An old name shared by several cached episodes is renamed for the one that comes earliest in the `downloaded` list, and left alone when none of them is listed
- [x] A file is left alone when its new name already exists, and nothing is ever deleted
- [x] Files whose names match no cached episode, and files that already have the new name, are untouched, so running it twice changes nothing more
- [x] A test covers each of the rules above with a temp folder
- [x] `cargo test` passes
