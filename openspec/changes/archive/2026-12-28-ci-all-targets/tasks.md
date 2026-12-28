## 1. Builds
- [x] 1.1 Homy Server: Linux x64 and arm64, macOS arm64, Windows x64
- [x] 1.2 Desktop app: Linux x64 and arm64, macOS universal, Windows x64
- [x] 1.3 iOS: simulator build, signed build when the secrets are there
- [x] 1.4 Android: APK and AAB

## 2. Tests of what is installed
- [x] 2.1 Homy Server: installed, first start, stop, restart, data kept, no Postgres left
- [x] 2.2 Desktop app: setup, sign in, Today, restart
- [x] 2.3 iPhone and iPad; Android phone and tablet
- [x] 2.4 The plugins' own tests count

## 3. Releases
- [x] 3.1 `release.yml` publishes every target; rehearsed by hand
- [x] 3.2 `docs/releasing.md` with the list of secrets; `README.md`, `CLAUDE.md`, `docs/mobile.md`
