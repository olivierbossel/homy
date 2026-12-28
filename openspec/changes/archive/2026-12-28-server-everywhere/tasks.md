## 1. Server
- [x] 1.1 The built-in database on Windows
- [x] 1.2 Options, `homy.toml`, `setup`
- [x] 1.3 `serve --managed`
- [x] 1.4 Announce on the network; name and `app` in `/api/health`

## 2. Builds
- [x] 2.1 Postgres runtime and smoke test for Windows
- [x] 2.2 `server-binary.yml`, used by `apps.yml` and `release.yml`

## 3. App
- [x] 3.1 The API client follows `/api/health`

## 4. Tests
- [x] 4.1 Unit tests: order of the options, questions, commands, announcement
- [x] 4.2 Integration tests: `/api/health`, a managed server from start to stop, found on the network
- [x] 4.3 Smoke tests: one port, stop with the program that runs it
- [x] 4.4 End-to-end: none of its own, no screen changes; `auth` covers signing up on the server

## 5. Documentation
- [x] 5.1 `docs/self-hosting.md`: Windows, options, discovery
