# Download names

Each download is saved as `<Show> - <YYYY-MM-DD>.mp3`, and the app finds it again by that name alone. The show and date don't identify an episode: in one real episode cache, 80 show-and-date pairs have more than one mp3, up to 9 on one day ("Addison Groove", 2024-12-22). Download one of them and the others count as downloaded. Clicking Download on another records it as done without fetching it, and playing it plays the first episode's audio. Adding the start time still leaves 14 pairs with different mp3s.

## The name

`<Show> - <YYYY-MM-DD> <id>.mp3`, e.g. `Rinse France Guest Show - 2026-10-29 2318258.mp3`. The episode id is the episode cache's key, so it's unique, and it stays the same if Rinse moves its files to new URLs. The show and date keep the folder readable in Finder and in other players. A partial download is the same name with `.mp3.part`.

The download folder, the "Group by show" setting and the lookup stay as they are: `downloaded_file` still works the name out from the episode, with no index of paths.

Not deduplicated: a recording listed under several ids (rebroadcasts, simulcasts, duplicate entries; 211 in that cache) is downloaded once per id, as it is today.

## Existing downloads

At startup, before any window opens, the app renames downloads that have the old name to the new one. It walks the download folder and its show folders, one level deep, and matches each `.mp3` and `.mp3.part` against the old names of the cached episodes.

- **One cached episode has the old name:** rename the file.
- **Several do:** the file holds whichever of them was downloaded first, since the others were only marked as downloaded. Rename it for the one that comes earliest in the download queue's `downloaded` list. If none of them is listed, leave the file alone.
- **The new name already exists:** leave the old file alone.

Nothing is deleted. A file left alone keeps its old name, and its episode shows as not downloaded until it's downloaded again. Files in folders that are no longer the download folder aren't found, as today.

The walk runs on every start, so there's no flag to store, and a download folder changed back to an older one gets migrated on the next start. It reads directory listings, not a path per cached episode, so it costs one listing per show folder.

Out of scope: comparing an ambiguous file's size with each candidate's `Content-Length`. Add it if users report many downloads left with old names.
