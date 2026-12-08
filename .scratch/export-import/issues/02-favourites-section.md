# 02: Favourites section

**What to build:** Both dialogs get a Favourites section, as `.scratch/export-import/spec.md` describes. Export writes the loved episodes in full from the episode cache, in the order they were loved, skipping loved ids missing from the cache as FAVS does. Import merges those episodes into the cache and adds their ids to the loves after the existing ones, so they list in FAVS straight away, even on a machine that has never cached them. Nothing goes to Last.fm.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] The Export dialog lists Favourites, ticked, or disabled while nothing is loved
- [ ] Exported favourites are whole cached episodes in loved order, without the loved ids missing from the cache
- [ ] The Import dialog lists Favourites with its count, disabled and unticked when the file has none
- [ ] Imported favourites list in FAVS straight away on a machine whose cache lacked them
- [ ] Existing loves stay, and an episode already loved isn't added twice
- [ ] Importing favourites sends nothing to Last.fm
- [ ] Imported loves survive a restart
