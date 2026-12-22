# Homy

Self-hostable household platform. See `openspec/config.yaml` for the stack and conventions, and
`openspec/specs/` for the current specs of each capability.

## Layout
- `server/` Rust workspace (Axum + sqlx + Postgres/pgvector). Entry: `crates/homy-api`.
- `apps/homy/` Tauri 2 + React 19 + Tailwind v4 app (desktop + mobile).
- `packages/api-client/` generated TS client (`pnpm gen:api` after changing server routes).
- `integrations/openclaw/` OpenClaw skill for Telegram/WhatsApp agents.
- `openspec/` specs and change proposals.

## Commands
- `docker compose up -d db` starts Postgres (pgvector) on :5433.
- `pnpm server` runs the API on :8787; `pnpm dev` runs the app in the browser; `pnpm tauri dev` runs the desktop app.
- `pnpm server:lint`, `pnpm server:test`, `pnpm lint`, `pnpm typecheck`, `pnpm test`.

## Workflow
- Each feature is an openspec change (`openspec/changes/<id>`): proposal, design, specs, tasks.
  Implement, run `openspec validate --strict <id>`, commit (conventional commit), then
  `openspec archive <id> -y`.
- All data is household-scoped: always filter by `household_id` from the auth context.
- Money is `amount_minor: i64` + `currency: String`.
- UI: follow `PRODUCT.md` / `DESIGN.md` (impeccable). Use the tokens in `apps/homy/src/ui/`.
