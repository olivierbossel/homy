# Homy

Self-hostable household platform. See `openspec/config.yaml` for the stack and conventions, and
`openspec/specs/` for the current specs of each capability.

## Layout
- `server/` Rust workspace (Axum + sqlx + Postgres/pgvector). Entry: `crates/homy-api`.
- `apps/homy/` Tauri 2 + React 19 + Tailwind v4 app (desktop + mobile).
- `apps/server/` Homy Server: a Tauri app that runs `homy-server serve --managed` (tray, first steps,
  options, logs, backups). Its window takes its components from `apps/homy/src` (`@`), its strings are
  `serverApp` in `packages/core`, and `homy.toml` is shared with `homy-server setup`.
- `packages/api-client/` generated TS client (`pnpm gen:api` after changing server routes).
- `packages/core/` platform-agnostic React logic (session, TanStack Query hooks, zod schemas, money/date
  formatting, EN/FR i18n). No DOM/Tauri APIs (lint-enforced) so a React Native app can reuse it.
  Put every new data hook and string here; the app only holds routing, UI and platform adapters.
- `integrations/openclaw/` OpenClaw skill for Telegram/WhatsApp agents.
- `openspec/` specs and change proposals.
- `apps/site/` homy.space: the public website and documentation (Astro, on Cloudflare Pages). It splits
  `docs/*.md` into pages (a new `##` heading needs its page in `src/data/docs.ts`, or the build fails) and
  makes the API reference from `openapi.json`. See `apps/site/README.md`.
- `dev/` development data (the Bossel household), replayed through the API by `pnpm dev:seed`;
  `dev/demo/` is an invented family, for the website's screenshots.

## Core and apps
Homy is a core (auth, households, Today, Inbox, files, AI, assistant/MCP, channels, settings) plus
apps the household owner turns on or off (Invoices, Subscriptions, Budget, Accounts, Documents,
Calendar, Contacts, Shopping, Todo). Each app has one folder per layer:
- server: `homy-core/src/apps/<id>/` (services + `tools.rs` for the assistant) and
  `homy-api/src/routes/apps/<id>.rs`; the registry is `homy-core/src/apps/mod.rs` (`AppId`).
- client: `packages/core/src/apps/<id>.ts` (hooks) and `apps/homy/src/apps/<id>/` (`page.tsx`,
  `manifest.ts`, optional `today.tsx`); the registry is `apps/homy/src/apps/index.ts`.
- AI agents (`/mcp`, `homy-api/src/mcp/`) reach a new route by themselves, through `find_operations`. `mcp/catalog.rs`
  says which areas (API tags) are open to them and which routes stay with the member; its tests fail when a new area, or a
  route that may reach people, secrets or delete, isn't decided on. Document each route (its `///` line is what agents
  search), and write a tool in `tools.rs` only for what members ask for often. Data with a setting for agents of its own
  (calendars, address books, mail) is only reached through tools that check it.
- A turned-off app answers 404 (app routers carry their `AppId`), and its tools, Today cards and
  links to it disappear. Never reach into another app's data unless the app is on (`AppSet`).

## Commands
- `docker compose up -d db` starts Postgres (pgvector) on :5433.
- `pnpm server` runs the API on :8787 on the development data (database `homy_dev`, `data-dev/`,
  fake mail/Telegram/WhatsApp); `pnpm dev:seed` rebuilds that data from `dev/seed` and restarts it
  (see `dev/README.md`). `pnpm server:plain` runs the API on `.env` as is (database `homy`, `data/`,
  real services). `pnpm live` (only when the user asks for it: it opens this computer) serves the
  development data and the built app at `HOMY_LIVE_URL`. On the development data the app has a **Dev** button (`apps/homy/src/dev`):
  simulated WhatsApp, Telegram and mail, "Open a tab as…" any member, outages, and snapshots of
  the data. `pnpm dev` runs the app on http://localhost:7420; `pnpm tauri dev` runs the desktop app.
- `pnpm server-app dev` runs Homy Server; first put a server beside it with
  `node scripts/server-app-binary.mjs <path to homy-server>`, or name one in `HOMY_SERVER_BIN`.
- CI: `ci.yml` checks the code; `apps.yml` builds every target and tests it as installed (`e2e/apps/`).
  A branch named `ci/…` runs `apps.yml` before it is merged. Releases: `docs/releasing.md`.
- `pnpm server:check` (after a batch of server changes: format, lint, API client and related tests, in one
  turn of the queue), or its parts: `pnpm server:lint`, `pnpm server:related` (the server tests of what the branch changes), `pnpm server:test`, `pnpm lint`, `pnpm typecheck`, `pnpm test`, `pnpm e2e`.

## Disk hygiene
Keep the checkout small: build outputs and caches are thrown away regularly, never committed.
- Rebuildable, safe to delete at any time: `server/target/` (Rust builds, grows by GBs a day:
  each change relinks the test binaries and keeps the old ones), `apps/homy/dist/`, `apps/*/src-tauri/target/`,
  `e2e/test-results/`, `e2e/playwright-report/`, `e2e/.data/` (e2e uploads), `data-dev/` (rebuilt by
  `pnpm dev:seed`, but `pnpm clean` leaves it alone; the user's snapshots of it are in
  `data-dev-snapshots/`, not rebuildable), `.impeccable/review/`
  screenshots once reviewed, and `node_modules/.vite`.
- Check sizes with `pnpm clean:check`; clean with `pnpm clean` (old incremental caches, stale test
  binaries, e2e output). Run it after each feature commit, and `pnpm clean:all` (full `cargo clean`)
  when `server/target` passes 10 GB or the disk has less than 20 GB free.
- `pnpm server`, `pnpm server:test` and `pnpm e2e` run `clean.mjs --auto` first: under 20 GB free
  it cleans every checkout (main and worktrees), skipping targets cargo is building; `forklift` empties free
  worktrees below 25 GB, and `forklift clean --all` removes them. A full disk
  stops OrbStack, and with it Postgres for every session.
- Keep the build small: debug builds carry no debug info (`server/Cargo.toml`), and the API's
  integration tests are one binary (`tests/it/`). Don't add debug info back or a new test binary.
  Panics and failed tests still name their file and line, backtraces only their functions. When you need
  the lines of the callers, for one run (it compiles Homy's crates again):
  `CARGO_PROFILE_DEV_DEBUG=line-tables-only RUST_BACKTRACE=1 pnpm server:related <name>`.
- `landing` and `full` build without the incremental cache (`checkEnv`, `forklift guide caches`): 2.4 GB less each,
  for a slower build when a landing changes the server.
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
The rules at the end of this file ("Working with others in this repository") hold here. What is particular to Homy:
- `forklift check` and `forklift land` run lint, types, unit tests, `pnpm server:check` and `pnpm e2e:related`;
  `forklift full` runs every test of both on `main` (settings in `forklift.json`, details in `e2e/README.md`).
- Finish by yourself, without asking: check, land, give the worktree back, then start `forklift full --due` in the
  background and go on. It doesn't hold back `**TASK COMPLETED**`: the next session reads its result with `forklift status`.
- A quick change of looks or words (corners, colors, a label) goes straight in the main checkout, with lint, types and a
  look in the app. What can hide, move or cover something, and any change of behavior, data or server, takes a worktree.
- A worktree given back is built again on the newest `main` in the background, last in the queue (`prepare` in `forklift.json`).
- `.claude/settings.json` holds Forklift's hooks for Claude Code: they refuse removing worktrees by hand and long commands
  in the foreground, ask for a word after 30 seconds of silence, and check `**TASK COMPLETED**`.
- Without `forklift` (a contributor's computer, CI), the same `pnpm` commands work by themselves, without waiting.
- While coding, name the test: `pnpm server:related photos`, `pnpm e2e:related photos`. A bare `cargo test -p …` has other
  features and compiles the outside libraries again. `cargo check` is enough for a server edit.
- Server changes: finish the batch of edits, then run `pnpm server:check` once, rather than lint, `gen:api`
  and tests one by one after each edit.
- Read `pnpm e2e:related --list` when a small change asks for many tests: find the file that asks, and report it or repair
  the choice as a task of its own. Add a test by hand when your change reaches something that the list doesn't show.
- Start builds with the `pnpm server*` scripts: they wait their turn (`scripts/queue.mjs`).
- Debug builds read the migrations from the checkout they run in (`homy_db::MIGRATOR`); releases carry them.
  A new migration compiles nothing. Never compile the path of a checkout into Homy: worktrees share builds.
- The server is built with `BUILD` of `scripts/server-binary.mjs`, so that it shares every library with the
  tests. `cargo build -p homy-api` or `cargo run -p homy-api` compiles homy-core once more.
- What the pickers know is in `scripts/e2e-related.mjs`, `server-related.mjs` and `uses.mjs`; a new
  generated file goes in `isGenerated`.
- Each feature is an openspec change (`openspec/changes/<id>`): proposal, design, specs, tasks.
  Implement, run `openspec validate --strict <id>`, commit (conventional commit), then
  `openspec archive <id> -y`.
- Every feature ships with end-to-end tests in `e2e/` for the main flows a member goes through,
  including the member/permission cases it adds, and with server integration tests
  (`server/crates/homy-api/tests/it/`: a file per area plus its `mod` line in `main.rs`) and unit tests.

## Conventions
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
  Name fields with `Label`, switches with `<Label variant="choice">` and groups with `Legend`
  (`components/ui/label.tsx`, DESIGN.md → Field labels), never with classes of your own.
  Add shadcn components with `pnpm dlx shadcn@latest add <name>` from `apps/homy`.
- Destructive actions are red, always (DESIGN.md → The Red Means Gone Rule): whatever deletes, removes, rejects,
  declines, revokes, disconnects, leaves or stops. `variant="destructive"` or `"destructive-ghost"` on a `Button`,
  `destructive: true` in a menu, never `text-destructive` by hand. Cancel, Close and Dismiss stay neutral.
- Picking a person always shows their picture before their name (DESIGN.md → The Face First Rule), with
  `components/person.tsx`: `MemberItem` in a `Select`, `MemberPicture` beside a checkbox or as the `mark` of a menu
  entry, `PersonInput` for a field that suggests people. Never a `datalist`, which can't show pictures.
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
- Items open in modals (DESIGN.md → The Modal Rule): what a member opens to read or edit is a
  `DialogContent` with a `size`, long content in a `DialogBody` and the buttons in a `DialogFooter`.
  A drawer is only for what is used alongside the page.
- Sharing (DESIGN.md → The One Share Rule): one **Share…** per item, which calls
  `openShare({ name, people, link, lists, … })` (`apps/homy/src/components/share/store.ts`). Give the
  ways the item supports; a new way is a field of `Shareable` and its panel in `window.tsx`.
  Links of every app follow the same rules:
  - Server: names, ends, passwords and the limit on wrong ones come from `homy-core/src/share_links.rs`.
    A link sees what its creator sees now, checked on every request; a child's waits for a guardian;
    guests make none. While locked it says nothing, not even its name. Log ids only.
  - What visitors may change is off by default, never beyond the creator's own rights, and can be
    undone (a version, the Trash) where the app has them.
  - App: `LinkFields`, `LinkOption` and `LinkRow` (`components/share/fields.tsx`) for the member,
    `LinkGate` for the visitor's page, and every link listed on the Shared page. A new kind of link
    joins `LinkKind` in `share_mail.rs`, so that it can be emailed, and `useSharedLinks`
    (`components/share/sources.tsx`). A new kind of item joins `SHAREABLE` (`spaces.rs`) and `KINDS`
    (`components/share/kinds.tsx`), which put it on the Shared page.
  - Test a visitor without an account: password, end, stop, nothing outside the item, and changes
    refused when the link doesn't allow them.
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

<!-- forklift: begin (forklift init writes this part again) -->
## Working with others in this repository

This project uses `forklift`: permanent worktrees, one build queue, merges in turn. `forklift guide` lists its guidelines;
read `forklift guide tests` before writing tests, and `forklift guide structure` before adding a shared module.

- Start a task with `forklift take <branch>`, and work in the folder it prints. Never create or remove worktrees, and don't
  edit files in the main checkout, except for a quick change of words or looks.
- While coding, run only the test of the thing you change. When a batch of edits is finished, run `forklift check` once.
- Merge with `forklift land`, never by hand. It tests your branch on top of the main branch, then moves it. After a conflict or a
  failure, repair in your worktree and land again.
- Once landed, stop what you started there and run `forklift give`. If the work must wait, commit it and run
  `forklift give --keep`.
- If a command waits for its turn, let it wait. Start other builds and slow tests with
  `forklift queue -- <command>`, unless the project's own command does it.
- Never make a test pass by repeating it, skipping it or giving it more time. Find the cause.
- When `forklift status` says that the full run failed, repair that before the next feature, and land it with `--fix`.
- To remove a worktree that forklift didn't make: `forklift remove <worktree>`, which saves its work first; never
  `git worktree remove --force`. `forklift rescue` brings saved work back.
- Take ports and a database name from `forklift env` when you start servers by hand.
- Never remove uncommitted work or a branch that isn't yours. Ask before publishing, pushing, deploying or deleting data.
- When forklift says that the disk runs low, ask the person whether to clean: show `forklift space`, the project first, then the whole
  disk. Remove only what they choose.
- When all worktrees are taken, say so and show `forklift status`: don't make room by yourself.

### Telling the person where the work is

`forklift guide reporting` has the details.

- Put a line `**PROGRESS n%** - <what is under way>` in every message until the task is done, and never stay silent for more than
  about 30 seconds: run `check`, `land`, `full` and other long commands in the background,
  follow them with `forklift follow` (Monitor tool in Claude Code), and pass on each line it prints.
- For a task with several steps, name them with `forklift steps "…" "…"`, and move on with `forklift step`. Show the `**OVERALL n%**`
  line it prints.
- To end, run `forklift done` and finish the message with the lines it prints, each on its own line: `**MERGED SUCCESSFULLY**`, then
  `**TASK COMPLETED**`. If the merge is blocked: `**WAITING FOR MERGE**`, with what blocks it.
- The person closes the session on `**TASK COMPLETED**`: never write it while something is left, failing or waiting, or a question
  to them is open.
<!-- forklift: end -->
