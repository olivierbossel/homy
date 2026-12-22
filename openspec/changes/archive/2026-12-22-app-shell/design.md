# Design

## Context

There is one server and several clients: desktop and mobile via Tauri now, React Native possibly
later. See proposal.md.

## Decisions

- **Three layers.** `api-client` holds the generated types and transport. `core` holds state,
  queries, validation, formatting and i18n, using only React and pure TS. `apps/homy` holds the
  routing, DOM UI and platform adapters. A React Native app would reuse `core` and provide its
  own storage adapter and UI.
- **Session state** is a zustand vanilla store persisted through an injected `KeyValueStorage`.
  It holds the server URL (each household self-hosts), the token and the active household. A 401
  clears the session.
- **Types are generated, never hand-written.** `homy-server openapi` dumps the document, and
  openapi-typescript writes `schema.d.ts`. openapi-typescript needs TypeScript 5.x, which is
  pinned in the workspace packages.
- **Routing** uses TanStack Router with code-based routes and two layout guards: Protected
  (server + token) and Public (auth pages).
- **UI** uses shadcn/ui (radix-nova) re-themed through CSS tokens in `src/index.css`. The look is
  pinned by user references: a soft ground, frosted `.panel` surfaces, an ink pill for selection,
  and one warm accent. Active tabs and nav share the same ink pill, set at the component level.
- **i18n** uses i18next with resources in `core`. The language is picked from the saved choice,
  then the device languages, then English.

## Risks / Trade-offs

- [Backdrop blur costs GPU on low-end devices] → `prefers-reduced-transparency` falls back to
  opaque panels.
