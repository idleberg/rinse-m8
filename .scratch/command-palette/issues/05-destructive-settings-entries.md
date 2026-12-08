# 05: Destructive settings entries

**What to build:** The palette runs the Settings view's destructive buttons, each behind the same confirm dialog as its button: `Settings: Clear Image Cache`, `Settings: Reset Download Folder` (only while a chosen folder is set and a default folder exists) and `Settings: Disconnect Last.fm` (only while connected). Clearing the image cache moves out of the Settings view into shared code, so the button and the palette run the same confirm and clear, and the Settings view's size reads Empty afterwards.

**Blocked by:** 01 (Palette with Tab entries)

**Status:** ready-for-agent

- [x] Clear Image Cache asks as the Settings button does, and clears the image cache only once confirmed
- [x] The Settings view and the palette share one way of clearing the image cache
- [x] Reset Download Folder asks, and is listed only when the Settings view would show its button
- [x] Disconnect Last.fm asks, and is listed only while connected
- [x] Cancelling any of the dialogs changes nothing
