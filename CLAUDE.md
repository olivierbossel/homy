# Homy

Self-hostable household platform. See `openspec/config.yaml` for the stack and conventions, and
`openspec/specs/` for the current specs of each capability.

## Layout
- `server/` Rust workspace (Axum + sqlx + Postgres/pgvector). Entry: `crates/homy-api`.
- `apps/homy/` Tauri 2 + React 19 + Tailwind v4 app (desktop + mobile).
- `packages/api-client/` generated TS client (`pnpm gen:api` after changing server routes).
- `packages/core/` platform-agnostic React logic (session, TanStack Query hooks, zod schemas, money/date
  formatting, EN/FR i18n). No DOM/Tauri APIs (lint-enforced) so a React Native app can reuse it.
  Put every new data hook and string here; the app only holds routing, UI and platform adapters.
- `integrations/openclaw/` OpenClaw skill for Telegram/WhatsApp agents.
- `openspec/` specs and change proposals.
- `dev/` development data (the Bossel household), replayed through the API by `pnpm dev:seed`.

## Core and apps
Homy is a core (auth, households, Today, Inbox, files, AI, assistant/MCP, channels, settings) plus
apps the household owner turns on or off (Invoices, Subscriptions, Budget, Accounts, Documents,
Calendar, Contacts, Shopping). Each app has one folder per layer:
- server: `homy-core/src/apps/<id>/` (services + `tools.rs` for the assistant) and
  `homy-api/src/routes/apps/<id>.rs`; the registry is `homy-core/src/apps/mod.rs` (`AppId`).
- client: `packages/core/src/apps/<id>.ts` (hooks) and `apps/homy/src/apps/<id>/` (`page.tsx`,
  `manifest.ts`, optional `today.tsx`); the registry is `apps/homy/src/apps/index.ts`.
- A turned-off app answers 404 (app routers carry their `AppId`), and its tools, Today cards and
  links to it disappear. Never reach into another app's data unless the app is on (`AppSet`).

## Commands
- `docker compose up -d db` starts Postgres (pgvector) on :5433.
- `pnpm server` runs the API on :8787 on the development data (database `homy_dev`, `data-dev/`,
  fake mail/Telegram/WhatsApp); `pnpm dev:seed` rebuilds that data from `dev/seed` and restarts it
  (see `dev/README.md`). `pnpm server:plain` runs the API on `.env` as is (database `homy`, `data/`,
  real services). On the development data the app has a **Dev** button (`apps/homy/src/dev`):
  simulated WhatsApp, Telegram and mail, "Open a tab as…" any member, outages, and snapshots of
  the data. `pnpm dev` runs the app on http://localhost:7420; `pnpm tauri dev` runs the desktop app.
- `pnpm server:lint`, `pnpm server:related` (the server tests of what the branch changes), `pnpm server:test`, `pnpm lint`, `pnpm typecheck`, `pnpm test`, `pnpm e2e`.

## Disk hygiene
Keep the checkout small: build outputs and caches are thrown away regularly, never committed.
- Rebuildable, safe to delete at any time: `server/target/` (Rust builds, grows by GBs a day:
  each change relinks the test binaries and keeps the old ones), `apps/homy/dist/`, `apps/homy/src-tauri/target/`,
  `e2e/test-results/`, `e2e/playwright-report/`, `e2e/.data/` (e2e uploads), `data-dev/` (rebuilt by
  `pnpm dev:seed`, but `pnpm clean` leaves it alone; the user's snapshots of it are in
  `data-dev-snapshots/`, not rebuildable), `.impeccable/review/`
  screenshots once reviewed, and `node_modules/.vite`.
- Check sizes with `pnpm clean:check`; clean with `pnpm clean` (incremental caches, stale test
  binaries, e2e output). Run it after each feature commit, and `pnpm clean:all` (full `cargo clean`)
  when `server/target` passes 10 GB or the disk has less than 20 GB free.
- `pnpm server`, `pnpm server:test` and `pnpm e2e` run `clean.mjs --auto` first: under 20 GB free
  it cleans every checkout (main and worktrees), skipping targets cargo is building. A full disk
  stops OrbStack, and with it Postgres for every session.
- Keep the build small: debug builds carry line tables only (`server/Cargo.toml`), and the API's
  integration tests are one binary (`tests/it/`). Don't add debug info back or a new test binary.
- The API's build is shared: `pnpm server` and the e2e tests reuse the binary of any checkout with the
  same `server/` (`scripts/server-binary.mjs`), so a change of the app alone never compiles Rust. When
  `server/` did change, a new worktree starts from the build of the closest checkout, Homy's crates included
  (`scripts/server-target.mjs`, run by the `pnpm server*` scripts: use them, or run it before the
  first `cargo` of a worktree) and only builds the crates that differ and those that use them.
- Builds and test runs of all worktrees take turns, two at a time (`scripts/heavy.mjs`, `HOMY_HEAVY`):
  start them with the `pnpm` scripts, and let one that waits wait.
- Each worktree has its own `server/target` (5–25 GB): remove a worktree and its branch once merged.
- Never delete data that can't be rebuilt: `.env`, `HOMY_DATA_DIR` (uploaded files), the Postgres
  volume, `TODO.md`, uncommitted work. Drop throwaway test databases (`homy_*_check`) when done.
- Keep screenshots, logs and scratch files in the session scratchpad, not in the repo.

## Dependencies
Keep the platform up to date: npm packages, Rust crates (server and `apps/homy/src-tauri`),
toolchains (Rust stable, Node, pnpm) and the Postgres/pgvector image.
- Check at least once a week. At the start of a session, run
  `git log -1 --grep '^chore(deps)' --format=%cr`; if the last dependency commit is older than
  7 days (or there is none), run `pnpm deps:check` (reports only: outdated packages, newer major
  versions of direct crates, `pnpm audit` and `cargo audit` advisories) and act on it before
  other work, or tell the user why not.
- Security advisories first, as soon as they show: update the crate or package, or its parent
  when it comes in transitively; when no fix exists, say so to the user.
- Patch and minor updates: all together (`pnpm update -r`, `cargo update` in each Cargo
  workspace), one `chore(deps): …` commit once lint, typecheck, unit, server and e2e tests pass.
- Major versions: one dependency (or one family, e.g. utoipa + utoipa-axum) per commit, after
  reading its changelog and migration guide; adapt the code and tests in the same commit. When
  a major needs a redesign or a real product trade-off, propose it to the user instead.
- Pin nothing without a reason; when a version must be held back, note why in the commit
  message so the next check doesn't retry it blindly.
- Work in a worktree: lockfiles (`pnpm-lock.yaml`, `Cargo.lock`) are shared files, so announce
  the update to the other sessions and merge it quickly to keep their rebases small.

## Logs
What happens is kept in Postgres (`homy-logs`) for admins, owners and AI agents to debug with.
- `tracing::warn!`/`error!` in Homy's code are kept by themselves. For something worth searching for,
  use `homy_logs::Entry::new(level, "area.event", message)…record()` with a stable dotted event name.
- Never log household content: titles, file names, amounts, mail text, what a member typed, tool input.
  Ids, codes, counts and durations only.
- Wrap calls to services outside Homy in `homy_logs::outbound("service", "operation", call)`.
- Use `homy_logs::spawn` instead of `tokio::spawn` for work that belongs to a request or a job, and
  `homy_logs::new_trace` for each turn of a scheduler, so that the trace follows.
- The app's own errors reach the logs by themselves (`packages/core/src/problems.ts`): crashes, uncaught
  errors, and what a query or mutation throws. Never catch an error only to hide it.
- What a member writes in a report lives in `problem_reports`, never in the logs.
- Item code that finds an item's space by itself sets it: `homy_logs::set(|d| d.space_id = Some(id))`.

## Workflow
- **One worktree per agent session.** Each session works in its own worktree
  (`.claude/worktrees/<name>`, on its own branch made from `main`) and commits there. No session
  owns `main` or works in the main checkout: never edit files there, never leave uncommitted work
  in it. Once the work is committed and tested, rebase the branch on `main` (retest if `main`
  moved) and fast-forward `main` to it from the main checkout: `git merge --ff-only <branch>`.
  Then remove the worktree and its branch (see Disk hygiene).
- Each feature is an openspec change (`openspec/changes/<id>`): proposal, design, specs, tasks.
  Implement, run `openspec validate --strict <id>`, commit (conventional commit), then
  `openspec archive <id> -y`.
- Quick and safe: checks never hold up the work. Run what the change can break, side by side where
  the parts are independent, and leave the rest to the background. When a check is slow, find out why
  and fix that (a build that could be shared, tests that don't relate) rather than wait or skip it.
- Every feature ships with end-to-end tests in `e2e/` (Playwright, real API + app, see
  `e2e/README.md`): cover the main flows a member goes through in the UI, including the
  member/permission cases the feature adds. Before committing, run
  `pnpm e2e:related`: it picks the spec files from what the branch changes, on its own ports and
  database (`--list` shows them and why; `pnpm e2e:related <name>…` runs others, e.g. the one that
  failed). A spec that passed isn't run
  again, in any checkout, until something it is about changes; after a failure, only what failed runs. Add a spec by hand when the change reaches a flow it doesn't list. After a rebase, run it
  again: only what `main` changed in its areas runs. Never wait for the whole suite: after merging,
  start `pnpm e2e:full --due` in the background (at most one a day and
  only when the code changed, on `main`, in its own checkout, low priority) and go on. When it fails (`--status`), fixing it comes before the next feature. It
  also runs at release. For the server, `pnpm server:related` does the same
  with the crates' unit tests and the areas of the integration tests; the daily full run covers all of
  them too. Server integration tests (`server/crates/homy-api/tests/it/`: a file per area plus its `mod` line in
  `main.rs`) and unit tests are still required.
- A new app or kind of data adds its demo data to `dev/seed/` (`apps/<id>.ts` and its line in
  `index.ts`) and checks that `pnpm dev:seed` still runs.
- All data is household-scoped: always filter by `household_id` from the auth context.
- Mine is the normal space; Family and other spaces are the exception. New items start in Mine
  unless the member picks another space; never default to Family. Lists mark the
  items of other spaces with the space's icon (`SpaceMark`) while several spaces are selected, and
  leave Mine bare; with one space selected nothing is marked. Spaces have no color.
  Pickers list Mine first.
- Money is `amount_minor: i64` + `currency: String`.
- UI: shadcn/ui components only, themed via tokens in `apps/homy/src/index.css`; follow `PRODUCT.md` /
  `DESIGN.md` (impeccable). Surfaces use `.panel`, module icons use `.tile` + `tileStyle(id)`.
  Add shadcn components with `pnpm dlx shadcn@latest add <name>` from `apps/homy`.
- Simple first (DESIGN.md): controls are at least 40px (44px on touch) through the size tokens
  (`--control`, `--control-sm`, `--control-xs`), a page header shows one main action in words and
  puts the rest in its Options menu (`PageMenu`), and one click opens. A new page joins the list in
  `e2e/tests/comfortable-ui.spec.ts`, which measures every control.
- Long pages (DESIGN.md → Long pages): the tools follow the member. Every page starts with
  `PageHeader` (`components/page-bar.tsx`), which turns into a slim bar once scrolled away; never
  write a page header by hand, never cap a list silently. A panel beside the content is
  sticky (`side-panel moves-with-bar`). A new page joins the list in `e2e/tests/long-pages.spec.ts`.
- Motion (DESIGN.md → Motion): nothing jumps. Every element that appears, leaves, turns or changes
  place has a transition, with the shared timing (`moves`, `moves-with-bar`, `useLeaving`), and none
  with reduced motion.
- Drawers float (DESIGN.md → The Floating Drawer Rule): always `SheetContent` with a `side` and a `size`,
  never flush with the edge of the window, never a width, position or corners of its own.
- Strings: add to both `packages/core/src/i18n/en.ts` and `fr.ts`.
- Development tools (`apps/homy/src/dev`, `scripts/fakes/dev.mjs`) never ship: only reach them
  behind `import.meta.env.DEV` (the build fails otherwise). They are the exception to two rules:
  their strings are English only and their hooks stay there, not in `packages/core`.
- Keyboard: everything works with the keyboard alone (DESIGN.md → Keyboard). Use real buttons,
  links and shadcn components; never hide the global focus outline or add your own focus ring; a
  control that shows on hover also shows on focus; a new module gets a `key` (`g` + letter) in its
  manifest; a page with its own shortcuts marks its root `data-page-shortcuts` and lists them on
  `?`. Each feature's e2e tests cover its main flow with the keyboard, and
  `e2e/tests/keyboard.spec.ts` lists every module page in its Tab walk.
- Cursor: everything clickable shows the pointer cursor. A global rule in `apps/homy/src/index.css`
  covers real buttons, links, form controls and ARIA roles, so use those and never set
  `cursor-default` on something clickable (DESIGN.md → Every control). `e2e/tests/cursor.spec.ts`
  lists every module page.
- Context menus: every item a member acts on (a file, a photo, an album, a shopping item, a
  document, an invoice…) opens a context menu with its actions, by right click on desktop and long
  press on touch screens (shadcn `context-menu`). It repeats the item's main actions (open, rename,
  move, share, compress, delete…) so a member reaches any of them in one gesture; the same actions
  stay reachable without it (buttons or a "…" menu) for keyboard and screen-reader users.
