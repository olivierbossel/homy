## Why
Away from home, Homy only works if the owner sets up a domain, HTTPS and port forwarding by hand,
guided by a paragraph in the docs and environment variables. Most households never get there, so
the apps stop working as soon as members leave the house. The app has nowhere that explains the
options or checks them.

## What Changes
- **Installation → Remote access** (admins): how members reach Homy right now (at home, Homy apps
  from anywhere, browsers and other services), with each way's setup and status.
- **Built-in tunnel** over iroh. The server runs an endpoint with a persistent key. The desktop
  and mobile apps reach it from anywhere: directly when they can, through a relay otherwise.
  Relays: n0's free public relays (default), the owner's own `iroh-relay`, or none. Apps signed in
  at home learn its pairing code by themselves. A new app can pair by scanning or pasting the code
  on the Connect screen. The app uses the server's address when it answers, and the tunnel
  otherwise.
- **Public address** set in the UI (replaces `HOMY_PUBLIC_URL`, which stays the default) and used
  for sign-in redirects, invitation links and calendar subscriptions. A **Check** runs from the
  server: the DNS record, the HTTPS connection, and whether the request reaches this Homy. Setup
  guides cover nginx (a generated server block), Caddy, and services that need no open ports.
- The bundled Caddy gets certificates on demand for the domain set in Homy (`/api/remote/tls-ask`).

## Impact
- Server: new crate `homy-tunnel` (shared with the Tauri app), `homy-core/src/remote.rs`,
  `homy-api/src/remote.rs` + `routes/remote.rs`, migration 0110, `AppState::public_url()`
  replacing `config.public_url` reads. New env: `HOMY_REMOTE_TUNNEL`, `HOMY_IROH_RELAY`.
- Apps: Tauri commands `remote_open`/`remote_close`. The session keeps a `remoteTicket`, and the
  effective base URL prefers the open tunnel. The Connect screen accepts a pairing code.
- Deploy: `deploy/Caddyfile` on-demand TLS; docs `self-hosting.md`.
- Limits: browsers can't use the tunnel. Phone backup through it runs while the app is open. The
  free relays are shared and rate limited.
