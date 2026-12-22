# Proposal

## Why

People need an app to use Homy: connect to their server, sign in, move between modules and manage
their household. The logic must be shareable with a future React Native app.

## What Changes

- `packages/api-client`: TypeScript types generated from the server OpenAPI, plus a typed fetch
  client with bearer and household headers.
- `packages/core`: platform-agnostic React code (session store with a storage adapter, TanStack
  Query hooks, zod form schemas, money and date formatting, EN/FR i18n). It has no DOM or Tauri
  imports, and lint enforces this.
- `apps/homy`: Tauri 2 + React 19 + Vite + Tailwind v4 + shadcn/ui. Includes the server connect,
  login and register screens, the app shell (floating nav panel on desktop, dock on mobile, Ask
  bar with a ⌘K palette), a Today screen, module placeholders, and Settings (household, members
  and invites, agent/API tokens, language and theme).
- Visual system: PRODUCT.md, the direction contract, and DESIGN.md (impeccable).

## Capabilities

### New Capabilities
- `app-shell`: how people connect, sign in, navigate and manage household settings in the app.
- `shared-client`: the platform-agnostic client layer reused by every Homy client.

### Modified Capabilities
- None.

## Non-goals

- Module features (each module has its own change). Mobile builds (`mobile` change).

## Impact

New `apps/homy`, `packages/api-client` and `packages/core`. The dev ports are 7420 (app) and 8787
(API).
