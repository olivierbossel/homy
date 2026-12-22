# Tasks

## 1. Shared packages

- [x] 1.1 `@homy/api-client`: openapi generation (`pnpm gen:api`), typed client, `ApiError`, `unwrap`; typecheck passes
- [x] 1.2 `@homy/core`: session store + storage adapter, provider, auth/household hooks, zod schemas, formatting, EN/FR i18n; vitest passes
- [x] 1.3 Biome rule forbidding DOM globals in `packages/core`; `pnpm lint` passes

## 2. App

- [x] 2.1 Tauri 2 + Vite + Tailwind v4 + shadcn/ui setup, Homy tokens, dev port 7420; `tsc` passes
- [x] 2.2 Connect, login and register screens with validation and plain-language errors
- [x] 2.3 Shell: nav panel, household switcher, user menu, mobile dock, Ask bar + ⌘K palette
- [x] 2.4 Today screen and module placeholders; Settings (household, members/invites, tokens, preferences)

## 3. Design system

- [x] 3.1 PRODUCT.md, direction contract, detector clean, finish review, DESIGN.md
- [x] 3.2 Screenshots light/dark × desktop/mobile reviewed
