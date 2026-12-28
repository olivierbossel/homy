## Decisions
- **Logic in `packages/core`** (`setup.ts`): reading what was typed, scanned or linked, which addresses to try, and what a
  check means. The app gives a `SetupAdapter` (find, scan, check, links); a browser has none, tests give a fake.
- **A native check.** A web view can't tell a refused certificate from no answer: `homy-discovery` asks `/api/health`
  itself and names the failure. Without it (a browser) the app falls back to `fetch` and "no answer".
- **Addresses without a scheme.** At home (private addresses, `.local`, names without a dot) `http` is tried first, with port
  8787 when none is given, then `https`. Elsewhere only `https`: a password never crosses the internet in clear.
- **A link never acts by itself.** It holds an address, a pairing code and an invitation, never a session, and nothing is
  contacted until the person confirms the address they see.
- **`.local` names before IP addresses** for servers found: routers change addresses, the name stays. The announcement
  holds the port, so that iOS needs no second lookup.
- **`homy-discovery`**: `mdns-sd` on desktops, `NsdManager` on Android, `NWBrowser` on iOS (no multicast entitlement).

## Risks
- iOS asks for the local network once; refused, the list stays empty: the other ways are always on the same screen.
