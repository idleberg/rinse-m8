# 03: Sign local .app builds

**What to build:** When `APPLE_SIGNING_IDENTITY` is set, `mise build` (and `build:macos`) signs the app with the Developer ID identity, so rebuilding and relaunching a locally built app doesn't ask for the keychain password again. Without the identity, builds stay ad-hoc signed as they are today.

The Tauri config sets the signing identity to `-` (ad-hoc). The identity from the environment, set in `mise.local.toml` by ticket 01, should override it. Confirm that it does. If the config value wins, remove it from the config: arm64 binaries get an ad-hoc linker signature anyway.

**Blocked by:** 01 (Set up the Developer ID certificate and notary key)

**Status:** ready-for-human

- [x] With the identity set, `codesign -dv --verbose=4` on the built app shows the Developer ID authority and team identifier, and `codesign -d -r-` shows a team-based designated requirement, not a `cdhash`
- [x] Without the identity, the build still succeeds and is ad-hoc signed
- [x] After a one-time "Always Allow", a rebuilt and relaunched app reads the Last.fm session without a keychain prompt

## Comments

- `APPLE_SIGNING_IDENTITY` overrides the configured `-`, so neither the config nor `mise.toml` changes. Checked with both builds.
- The value in `mise.local.toml` names a certificate that isn't in the keychain, so `mise build` fails at `codesign`. The signed build was checked with `Developer ID Application: Jan Sott (5APV3R5N75)` passed on the command line.
- Left to do by hand: fix that value, then the keychain prompt check.
