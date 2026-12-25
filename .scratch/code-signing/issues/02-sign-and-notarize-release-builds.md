# 02: Sign and notarize release builds

**What to build:** A tagged release produces macOS DMGs and updater archives that are signed with the Developer ID certificate, notarized and stapled, for both Apple Silicon and Intel. Users who download the app don't get Gatekeeper's "unverified developer" warning. After a one-time "Always Allow", updating no longer asks for the keychain password.

The release workflow passes the `APPLE_*` secrets from ticket 01 to the Tauri build. Tauri then imports the certificate into a temporary keychain, signs with the hardened runtime, notarizes and staples, and the DMG and updater archive are built from the stapled app. Tauri reads the notary API key from a file, so a macOS-only step writes `APPLE_API_PRIVATE_KEY` to the runner's temp directory and the build gets that path as `APPLE_API_KEY_PATH`. Windows and Linux builds are unchanged. There is no entitlements file unless notarization or launching the app shows that one is needed.

**Blocked by:** 01 (Set up the Developer ID certificate and notary key)

**Status:** ready-for-agent

- [x] The release workflow's macOS builds receive the certificate, identity and notary key secrets, and the key file is written only on macOS
- [ ] Both macOS jobs log signing with the Developer ID identity and notarization as accepted, and the app is stapled
- [ ] `spctl -a -vv` on the installed app from the release DMG reports `source=Notarized Developer ID`, and `xcrun stapler validate` succeeds
- [ ] The in-app updater moves the previous, ad-hoc-signed version to the signed one
- [ ] Windows and Linux release builds still succeed
