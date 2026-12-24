## 1. Server
- [x] 1.1 Migration 0110: public_url, tunnel_enabled, relay_mode, relay_url on instance_settings (NULL follows env)
- [x] 1.2 `homy-core::remote`: settings, validation (https domain, relay URL), env defaults
- [x] 1.3 `homy-tunnel` crate: endpoint per relay mode, pairing codes, accept loop, app dialer
- [x] 1.4 `Remote` service: iroh.key in the data dir, start/restart/stop, status, public address cache
- [x] 1.5 Tunnel streams served by the whole app (hyper over QUIC streams)
- [x] 1.6 Routes: GET/PATCH /instance/remote, POST /instance/remote/check, GET /remote/connect-info, /remote/tls-ask, /remote/echo/{nonce}
- [x] 1.7 Every public address read goes through `AppState::public_url()`
- [x] 1.8 Env: HOMY_REMOTE_TUNNEL, HOMY_IROH_RELAY; OpenAPI client regenerated

## 2. Apps
- [x] 2.1 Tauri commands remote_open / remote_close over `homy-tunnel`
- [x] 2.2 Session: remoteTicket (kept), tunnelUrl (not kept), base URL prefers the tunnel
- [x] 2.3 Choose address or tunnel at start, when the network returns and when the app comes back
- [x] 2.4 Signed-in apps keep the server's pairing code
- [x] 2.5 Connect screen accepts a pairing code
- [x] 2.6 Installation → Remote access tab: summary, tunnel (switch, relay, status, code + QR), domain (address, check, nginx/Caddy/no-ports guides)
- [x] 2.7 EN/FR strings

## 3. Deploy and docs
- [x] 3.1 Caddyfile: on-demand TLS asking Homy
- [x] 3.2 self-hosting.md and .env examples

## 4. Tests
- [x] 4.1 Integration: settings and validation, 403, env defaults, connect-info, tls-ask, OAuth redirect uses the saved address, check of an unresolvable domain, tunnel round trip with relays off, same key after restart
- [x] 4.2 Unit: public address normalization, pairing codes, nginx/Caddy generators, address-or-tunnel choice
- [x] 4.3 e2e: admin sets a domain and sees the guides and the failed check; turns the tunnel on and gets a pairing code; a member gets 403
