## Context
e2e (`e2e/scripts/start-api.mjs`) runs the API on `homy_e2e` with fake Telegram, WhatsApp bridge,
IMAP and SMTP servers. Each test builds its own household through the API. Development used the
default `homy` database with hand-made data.

## Decisions

### Replay through the API, not a dump
The dataset is TypeScript steps that call the API as each member, like the apps do. A database dump
or a `.homy` archive would break on migrations, can't be read in a diff, and skips the jobs real data
goes through (statement parsing, mail monitors, EXIF, storage imports). Replaying keeps the data
valid as the schema changes. A step that breaks shows which API changed.

### Git is the truth, one way
`dev:seed` always starts from an empty `homy_dev` and `data-dev/`. Changes made in the app are not
written back: keeping something means adding it to the seed. That keeps the dataset reviewable and
the same on every computer.

### Separate database, folder and ports
`homy_dev` and `data-dev/` (ignored by git, untouched by `pnpm clean`), next to `homy`/`data/` for
`pnpm server` and `homy_e2e`/`e2e/.data` for e2e. The scripts derive the database name and never
take it from the environment. They refuse a Postgres that isn't on this computer, and refuse to run
while the dev ports are in use. The API keeps 8787 by default so the app needs no change. The fakes
use 8781–8783, apart from e2e's 8791–8793.

### Relative dates, anchored on the seed day
`lib/dates.ts` gives days, times (Europe/Zurich) and months relative to an anchor. `dev:seed` writes
the anchor to `data-dev/seed.json`, and `dev:server` reads it back, so the fake mailboxes serve the
same dated mail after a restart.

### Shared fakes
The fakes moved from `e2e/scripts/start-api.mjs` to `scripts/fakes/{imap,smtp,http}.mjs` without
changing their behaviour. Additions:
- the IMAP password and the bot's username are options;
- the SMTP outbox records `at`;
- `GET /mail` shows the outbox as a page;
- control endpoints also answer under `/fake/`;
- the WhatsApp link state and the outbox can be saved (`data-dev/fakes.json`).

Mailboxes are built in `seed/mail.ts` (MIME with PDF attachments) rather than static `.eml` files, so
mail dates and invoice due dates follow the anchor.

### Realistic inputs
- Photos: 19 Unsplash photos (2 MB) committed without metadata. EXIF with the date, time zone, GPS and
  camera is written at upload, so events and places form.
- PDFs: a small text-PDF writer (Helvetica, WinAnsi) for invoices with an IBAN and QR reference,
  letters and contracts.
- Bank: a camt.053 statement with three months of bookings, using merchants Homy categorises.

### Short dev passwords
The owner chose short passwords for the dev accounts (`f4nny`). Registration takes its minimum from
`HOMY_MIN_PASSWORD_LENGTH` (default `MIN_PASSWORD` = 10, at least 4), and only `dev-server.mjs`
lowers it. Sign-in has no length rule, so nothing else changes.

## Risks
- A seed step can fail after an API change. The error names the call, and the fix goes in the same
  change as the API.
- Seeding with an AI provider set in `.env` runs AI jobs on the dataset, like real use would.
