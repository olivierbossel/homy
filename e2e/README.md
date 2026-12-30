# End-to-end tests

Playwright drives the real app against a real API. Every feature adds its flows here
(see `CLAUDE.md`).

```sh
docker compose up -d db   # Postgres
pnpm e2e:related          # the tests of what the branch changes, on its own ports and database
forklift full --due       # everything on main, server tests included, in the background; forklift status shows the last run
pnpm e2e                  # everything (at release): starts the API (port 8790, database homy_e2e) and the app if needed
pnpm e2e -- --ui          # interactive
pnpm e2e -- --project=mobile
E2E_WORKERS=4 pnpm e2e    # more workers (default 2: one API serves them all)
```

- `pnpm e2e:related` and `pnpm server:related` wait for a place in the queue of `forklift` (two runs at once for
  every checkout, the shortest first), and end with how long they compiled and tested. `forklift progress` says how far they are.
- A test that passed isn't run again until something it is about changes. The full run skips only what passed on the
  same code, other test files aside: after the repair of one spec, it runs that one and what hadn't passed. A change of
  the app, the server or a shared helper runs everything.
- A component asks for the tests of the pages that use it. A part loaded on demand (`lazy(() => import(…))`, as
  the editors) asks for the specs that open it instead: those that name one of its `data-testid`. So give such a
  part a test id and name it in the spec, not in a helper; otherwise every page that holds it is asked.
- `scripts/start-api.mjs` creates the `homy_e2e` database if missing and runs the API on it with
  sign-up on and AI off. A server already listening on 8790 is reused (outside CI).
- Next to the API it runs the fakes of `scripts/fakes` (shared with the development data in `dev/`):
  a fake Telegram Bot API (`E2E_TELEGRAM_PORT`, 8791) and a fake IMAP
  server (`E2E_IMAP_PORT`, 8792; any user, password `app-pass`). `deliverMail()` in
  `tests/helpers.ts` puts a message in a user's mailbox. Under `/bridge` the same fake
  answers as the WhatsApp bridge (`HOMY_WA_BRIDGE_URL`): `POST /e2e/bridge/link {household}`
  "scans" the QR code, `GET /e2e/bridge/sent` lists what it sent.
- Running next to another checkout: give it its own ports and database, e.g.
  `E2E_API_PORT=8890 E2E_TELEGRAM_PORT=8891 E2E_IMAP_PORT=8892 E2E_APP_URL=http://localhost:7520
  E2E_DATABASE_URL=postgres://…/homy_e2e_other E2E_DATA_DIR=/tmp/homy-e2e-other`, and start the
  app with `VITE_HOMY_SERVER=http://127.0.0.1:8890 VITE_HOMY_DEV_FAKES=http://127.0.0.1:8891
  VITE_HOMY_DEV_TOOLS=off vite --port 7520`.
- The development tools (Dev button) are hidden, so they don't get in other tests' way:
  `dev-tools.spec.ts` turns them on with `localStorage["homy.dev-tools"] = "on"`.
- Each test makes its own household with `household()` in `tests/helpers.ts`, so tests never share
  data and can run in parallel. Seed with the API helpers, then act in the UI as a member with
  `signedIn()`.
- Import `test` and `expect` from `./test`, not `@playwright/test`: it closes the browser contexts a
  test opened, which otherwise fill the memory of a CI machine.
- Cover the member side too: private versus Family, a child profile, an app turned off.
- Tests tagged `@mobile` also run on a phone viewport.
- `tests/admin.spec.ts` changes installation-wide settings, so it runs in its own `admin` project
  after every other test, one test at a time, and puts the settings back. `admin()` signs in as
  `admin@e2e.test` (`HOMY_ADMIN_EMAILS`); `global-setup.ts` reopens signup before each run.
