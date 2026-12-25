# 04: Sign `mise dev` builds

**What to build:** When `APPLE_SIGNING_IDENTITY` is set, `mise dev` re-signs the debug binary with that identity and the bundle id `com.idleberg.rinse-m8` before each launch, so dev rebuilds don't ask for the keychain password. Dev, local and release builds then share one identity and the same keychain entries.

Planned approach: on macOS, a cargo runner (a small shell script) runs `codesign` on the `rinse-m8` binary and then starts it. Test binaries pass straight through, and so does everything when the identity isn't set. First check that Tauri's `dev` launches the binary through cargo's runner. If it spawns the binary itself, stop and report back before picking another way in.

**Blocked by:** 01 (Set up the Developer ID certificate and notary key)

**Status:** ready-for-human

- [x] Checked that `tauri dev` launches through cargo's runner
- [x] With the identity set, `codesign -dv` on the debug binary shows the Developer ID authority and the bundle id as its identifier
- [ ] After a Rust change and the automatic rebuild, the relaunched app reads the Last.fm session without a keychain prompt
- [x] Without the identity, `mise dev` runs as before
- [x] `mise test:rust` passes, and CI is unaffected

## Comments

- `tauri dev` (CLI 2.13.0) launches with `cargo run`, so the runner is in `src-tauri/.cargo/config.toml` and the script is `scripts/sign-dev.sh`.
- Checked with `cargo run` rather than `mise dev`, with and without the identity. `cargo test` runs through the script unsigned.
- Left to do by hand: the keychain prompt check.
