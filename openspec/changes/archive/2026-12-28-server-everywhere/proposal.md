## Why
Homy's server runs on Linux and macOS only, is built only for releases, and is set up through environment variables. A
household should run it on the computer it has, choose its folder and port in plain words, and have apps find it.

## What Changes
- A Windows (x64) server with its built-in database, tested like the others.
- Options on the command line and in `homy.toml` (data folder, port, who can connect, name…); `homy-server setup` asks.
- `serve --managed`: a program runs the server, reads how it is and gives it orders (for Homy Server, the next app).
- The server announces itself on the home network, with a name and never a household's.
- One port for everything becomes a rule that the release tests check.
- Every platform's server is built and tested on each change (`apps.yml`), by the workflow releases use.

## Non-goals
- Language models on Windows; Intel Macs; Windows on arm64.
- The window and tray icon of Homy Server, and the apps' list of servers found: the next changes.

## Impact
- Specs: `packaging`, `embedded-database`, `platform-foundation`, `remote-access`.
- Code: `homy-db/src/embedded.rs`, `homy-api` (`options`, `setup`, `managed`, `discovery`, `main`), workflows, scripts.
