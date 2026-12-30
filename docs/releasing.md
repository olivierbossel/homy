# Releasing Homy

A release is a tag. GitHub builds the server, Homy Server and the apps for every platform, tests each as a
household installs it, and publishes them only when all of them passed.

```bash
node scripts/version.mjs 1.2.3           # writes the version everywhere
git commit -am "chore: release 1.2.3"
git tag v1.2.3 && git push origin main v1.2.3
```

Rehearse first: **Actions → release → Run workflow** builds and tests everything and publishes nothing.
GitHub often has no free Mac and drops the job after 15 minutes; `ask-again.yml` then asks for it again.
Then go through the checklist of [mobile.md](mobile.md) on real devices: a simulator has no camera, no mobile
data and doesn't ask for the local network.

## What comes out

| File | For |
| --- | --- |
| `homy-server-<version>-<platform>.tar.gz` / `.zip` | The server alone: Linux x86-64 and arm64, macOS on Apple silicon, Windows |
| `homy-server-app-<version>-…` `.deb` `.AppImage` `.dmg` `.exe` | Homy Server, for a computer with a screen; same systems |
| `homy-<version>-…` `.deb` `.AppImage` `.dmg` `.exe` | The Homy app for computers; the macOS one is for Apple silicon and Intel |
| `homy-<version>-android.apk` / `.aab` | The Android app, to install directly / for the Play Store |
| TestFlight | The iPhone and iPad app |
| `homy-server-app-<version>-aarch64-apple-darwin.app.tar.gz`, `server-app.json` | What installed Homy Servers read to update themselves; only with the update key |
| `SHA256SUMS` | Checksums of all of them |

## Signing

Every secret is optional. Without them the same files come out unsigned, the run carries a warning, and people
see their system's message about an unknown developer. They are only used on `main` and tags, never for a
pull request. Add them in **Settings → Secrets and variables → Actions**.

### Apple (needs a paid Apple Developer membership)

| Secret | What it is |
| --- | --- |
| `APPLE_CERTIFICATE` | The **Developer ID Application** certificate with its key, exported as `.p12`, in base64 (`base64 -i file.p12`) |
| `APPLE_CERTIFICATE_PASSWORD` | The password chosen at that export |
| `APPLE_API_ISSUER` | App Store Connect → Users and Access → Integrations: the issuer ID |
| `APPLE_API_KEY` | The ID of a key made there, with the **App Manager** role |
| `APPLE_API_KEY_CONTENT` | The `.p8` file of that key, as it is (it can be downloaded only once) |
| `APPLE_TEAM_ID` | The team's ID, from the membership page |
| `IOS_CERTIFICATE` | The **Apple Distribution** certificate, `.p12` in base64 |
| `IOS_CERTIFICATE_PASSWORD` | Its password |
| `IOS_MOBILE_PROVISION` | An **App Store** provisioning profile for `ch.homy.app`, in base64 |

TestFlight also needs the app to exist in App Store Connect, with the bundle ID `ch.homy.app`.

### Android

| Secret | What it is |
| --- | --- |
| `ANDROID_KEYSTORE` | A keystore with one key, in base64 |
| `ANDROID_KEYSTORE_PASSWORD` | Its password |

Without it, each APK carries a key made for that run: it installs, but the next one can't replace it without
uninstalling the app first. Keep the real keystore safe: Android accepts no update signed with another.

### Updates of Homy Server

| Secret | What it is |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | The update key, made once with `pnpm --filter @homy/server-app tauri signer generate -w <file>` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password |

Its public half is `plugins.updater.pubkey` in `apps/server/src-tauri/tauri.conf.json`. An installed app only
accepts updates signed with this key, whatever Apple and Windows say of them. **Keep a copy outside GitHub**: it can't be
read back from there, and apps that are installed can't be given another one. Without it the release comes with a warning,
and nobody's app finds it. Without a public key in the configuration, the app doesn't look for updates at all.

To try an update with a development build, give it a list and the public key that signed the file:
`HOMY_UPDATE_FEED=http://localhost:…/server-app.json HOMY_UPDATE_KEY=… pnpm server-app dev`.

### Windows

Not signed. SmartScreen asks once: **More info → Run anyway**.
