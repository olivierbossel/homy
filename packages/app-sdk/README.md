# The SDK of external apps

`homy.js` is the only file of the SDK. `pretend.js` stands in for Homy while writing or testing an app. A package in `apps/external/<id>/` imports it as `./homy.js`: the server adds it.

- `homy-app.json`: name, page, collections and permissions (`server/crates/homy-core/src/external/packages.rs`).
- Scripts are files, never written in a page. No request leaves the frame: use `records`.
- Start with `<body hidden>` and show it once `ready` has resolved and the page listens: what a member does before is lost.
- `calendar`, `todo`, `contacts` and `shopping` need their permission, and may answer 403 or 404: an app works without them.
- `ready` gives `{ name, language, dark, permissions }`; colors come as CSS variables (`--background`, `--primary`…).

The rules and their reasons: `openspec/changes/external-apps/design.md`.
