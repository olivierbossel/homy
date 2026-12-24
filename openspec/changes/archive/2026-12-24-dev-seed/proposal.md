## Why
Developing Homy needs accounts with data that look like a real household's. Today each developer
makes their own by hand in the `homy` database. That data is lost on a new computer, falls behind
as apps are added, and was never loaded the way real data is (mail sync, statements, photo EXIF).
e2e tests already have their own isolated data and fakes, but nothing exists for day-to-day
development.

## What Changes
- A development dataset in git (`dev/seed`): the Bossel household (an owner, two adult members,
  a child) with data in every app and core area, replayed through the public API.
- `pnpm dev:seed` drops and rebuilds a dedicated `homy_dev` database and `data-dev/` folder from it.
  `pnpm dev:server` runs the API on that data later.
- Dates in the dataset are relative to the seed day, so Today, the calendar, budgets and due
  invoices stay current.
- Fake services for development: IMAP mailboxes filled from the dataset, an SMTP outbox readable
  in a browser, a Telegram Bot API and a WhatsApp bridge. They are the e2e fakes, moved to
  `scripts/fakes` and shared by both.
- Real photos with generated EXIF, and generated PDFs (invoices, letters, contracts) and camt.053
  statements, so mail monitors, statement import and photo events run on realistic input.
- `HOMY_MIN_PASSWORD_LENGTH` server setting (default 10, at least 4). The dev server sets it to 4
  for the dataset's short passwords. Production keeps 10.
- `CLAUDE.md` rule: a new app or kind of data adds its demo data to `dev/seed`.

## Impact
- New: `dev/` (workspace package `@homy/dev`, typechecked), `scripts/dev-server.mjs`,
  `scripts/dev-seed.mjs`, `scripts/fakes/`.
- Changed: `e2e/scripts/start-api.mjs` uses `scripts/fakes`, same behaviour and ports; `package.json`
  scripts; `.gitignore` (`/data-dev/`).
- Server: `HOMY_MIN_PASSWORD_LENGTH` in `config.rs`, passed to `auth::register`. No app or API
  change. Nothing in `dev/` ships.
