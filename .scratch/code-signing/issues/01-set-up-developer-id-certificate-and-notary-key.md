# 01: Set up the Developer ID certificate and notary key

**What to build:** The Apple and GitHub setup that the other code-signing tickets need, done by hand. It needs the Account Holder.

macOS builds are ad-hoc signed today. An ad-hoc signature's identity is a hash of the code, so it changes with every build. The keychain recognises the app that wrote an entry by that identity, which is why each new build asks for the keychain password for the Last.fm and Bluesky entries. A Developer ID signature's identity is the bundle id plus the team ID. It stays the same across builds, so release, local and dev builds that all use one Developer ID certificate and the bundle id `com.idleberg.rinse-m8` share the keychain entries without a prompt. Notarizing release builds also removes Gatekeeper's "unverified developer" warning.

Steps:

1. In Xcode → Settings → Accounts → your team → Manage Certificates, add a _Developer ID Application_ certificate. The certificate and its private key go into the login keychain.
2. `security find-identity -v -p codesigning` lists `Developer ID Application: <Name> (<TEAMID>)`. That whole string is the signing identity.
3. In Keychain Access → login → My Certificates, export the certificate together with its key as a `.p12` and set a password. Then run `openssl base64 -A -in DeveloperID.p12 -out cert-base64.txt`.
4. In App Store Connect → Users and Access → Integrations → App Store Connect API → Team Keys, add a key with the _Developer_ role. Note the Key ID and the Issuer ID, and download `AuthKey_<KEYID>.p8`. It can be downloaded only once.
5. Add the repository secrets:

   ```sh
   gh secret set APPLE_CERTIFICATE < cert-base64.txt
   gh secret set APPLE_CERTIFICATE_PASSWORD          # the .p12 password
   gh secret set APPLE_SIGNING_IDENTITY              # "Developer ID Application: <Name> (<TEAMID>)"
   gh secret set APPLE_API_ISSUER                    # Issuer ID
   gh secret set APPLE_API_KEY                       # Key ID
   gh secret set APPLE_API_PRIVATE_KEY < AuthKey_<KEYID>.p8
   ```
6. Add `APPLE_SIGNING_IDENTITY = "Developer ID Application: <Name> (<TEAMID>)"` to the `[env]` of the gitignored `mise.local.toml`.
7. Delete the `.p12` and `cert-base64.txt`. Keep the `.p8` in a password manager.

**Blocked by:** None (can start immediately once Apple activates the membership)

**Status:** ready-for-human

- [ ] `security find-identity -v -p codesigning` lists the Developer ID Application identity
- [ ] The six `APPLE_*` secrets are set on the repository
- [ ] `mise.local.toml` sets `APPLE_SIGNING_IDENTITY`
- [ ] The exported `.p12` and its base64 file are deleted, and the `.p8` is stored safely
