# Development data

The Bossel family: four accounts with data like a real household's. It lives in git and is
rebuilt on any computer with one command. It is for development only. e2e tests never see it
(they make their own households in `homy_e2e`).

```sh
docker compose up -d db
pnpm dev:seed      # rebuild homy_dev + data-dev/ from dev/seed, then keep the API running
pnpm dev           # the app; sign in on http://127.0.0.1:8787
pnpm server        # later: the same API on the same data, without reseeding
```

In the worktree of a task, `forklift demo` does all of this at once (`scripts/demo.mjs`): the API and the app at an address of
their own, on a database (`homy_dev_lane_…`) and a `data-dev/` that go away once the task is merged.

| Member | Email | Password | |
|---|---|---|---|
| Olivier Bossel | olivier.bossel@gmail.com | 0l1v13r | owner, installation admin, English |
| Gisèle Bossel | gisele.bossel@gmail.com | g1s3l3 | member, French |
| Sébastien Bossel | sebastien.bossel@gmail.com | s3b4st1en | member, French |
| Fanny Bossel | fanny.bossel@gmail.com | f4nny | child, French |

These passwords are in git, so use them only on this dev server. They are shorter than the
server's 10-character minimum, so the dev server sets `HOMY_MIN_PASSWORD_LENGTH=4`.

## What's in it

Everything goes through the API the apps use, so the data is stored the way real data is: rows
in Postgres, files in `data-dev/files`, background jobs (mail sync, photo analysis, storage
imports).

- **Household**: Family, a "Parents" Space (Olivier and Gisèle), and each member's own Space.
  Every app is on.
- **Money** (Olivier): the family account with three months of transactions, imported from a
  camt.053 statement like a bank export, plus cards, savings, 3a, the others' own accounts, a
  Family budget, invoices (one overdue, one paid), subscriptions (one cancelled), goals and a shared
  expense.
- **Documents**: Family folders (Logement, Assurances, Impôts/2025, École, Santé, Voiture) with
  PDFs (one letter in German, to translate), and private papers. Fanny's document shared to Family
  waits for a parent's OK.
- **Calendar**: weekly events (piano, bins, groceries), appointments, a ski camp, past events.
  Sébastien has a private "Foot" calendar and Olivier a "Travail" one. Sunday's dinner has a guest,
  so its invitation is in the fake outbox.
- **Contacts**, **Shopping**, **Chores** (Fanny's rewards, one approval waiting).
- **Rewards**: Fanny's pocket money, a prize to give her, challenges, a streak, a family goal and
  tasks with a reward, two of them waiting for a parent.
- **Todo**: the kitchen renovation (sections, sub-tasks, people, comments) in Family, and private lists.
- **Photos**: 19 real photos in `assets/photos` (Unsplash licence, see `CREDITS.md`). The seed
  gives them EXIF dates and places, so they form events (Zermatt, ski weekend, brunch,
  Montreux) and a Family album. Fanny's photos wait for a parent's approval, like any child's
  upload. Behind them are about 330 photos of the last four years (`seed/apps/photo-library.ts`):
  trips with their albums, walks, home. They are downloaded from Lorem Picsum at the first seed and
  kept in `dev/.cache/photos`; without a network the seed goes on without them.
- **Inbox**: a scanned parking fine, a club registration, and an event Olivier is invited to. Nobody
  has chosen a confidence, so everything waits.
- **Storage**: `data-dev/storages/nas` connected as "NAS du salon", with its photos and scans
  imported. A WebDAV storage is added too when `docker compose --profile storage up -d` runs.

Dates are relative to the day you seed: "the dentist in 6 days" and "the invoice due in 10
days" stay current. Reseed to bring everything up to date (`data-dev/seed.json` holds that day).

## The Dev button

With `pnpm server` and `pnpm dev` running, the owner has a **Dev** button at the bottom right of
the web app:

- **WhatsApp**, **Telegram**: the member's chat with the agent. Text, photos and files go through
  the same code as real messages. The agent needs an AI provider: put `ANTHROPIC_API_KEY=…` (or
  `HOMY_AI_PROVIDER=ollama` and `HOMY_OLLAMA_URL`) in `.env`, where it survives `pnpm dev:seed`.
- **Mail**: what Homy sent the member, and a form to deliver a mail to their mailbox.
- **Open a tab as…**: a new tab signed in as another member, with their own devices, language and
  theme. Your own tab doesn't change. Reloading keeps the member; close the tab to stop.
- **Side by side**: two or more members on one page, each signed in on their own.
- **Run now**: the member's digest, a mail check, and a test reminder (an event that starts now;
  Homy sends due reminders every minute).
- **Outages**: Telegram or WhatsApp down for the household, its WhatsApp phone unlinked, the
  member's mailbox refusing the password, or mail to them refused. They end with `pnpm server`.
  AI calls don't go through the fakes, so an AI outage can't be simulated.
- **Snapshots**: save the database and `data-dev/` under a name, and go back to them in seconds.
  `pnpm dev:seed` saves the fresh dataset as `seeded` and keeps the others.

`localStorage["homy.dev-tools"] = "off"` hides the button. The code is in `apps/homy/src/dev` and
`scripts/fakes/dev.mjs`; it is never in a built app. Its API opens a session as any member, so it
answers this computer and the development app only.

## At a real address

`pnpm live` puts the same household at an address on the internet, to try Homy from a phone away from home, with
a real Telegram bot or with an AI agent. The web app, the API, `/mcp` and `/dav` answer on one port. It
only runs when you ask for it, beside `pnpm server` or without it: its data is its own (`homy_dev_live`,
`data-dev-live/`).

Each start checks that data and seeds it from `dev/seed` when it is missing or incomplete, before the
address opens: accounts, files, photos, documents, everything. What you change stays from one start to the
next; `pnpm live --seed` throws it away and seeds again.

It needs macOS with Homebrew's Caddy, a reverse proxy with HTTPS in front, and one line in `.env`:

```sh
HOMY_LIVE_URL=https://homy.example.org
```

```
internet -> your reverse proxy (HTTPS) -> Caddy on this computer, :8788 -> the API, 127.0.0.1:8789
```

Forward the domain to `http://<this computer>:8788`, with the settings of
[Nginx Proxy Manager](../docs/self-hosting.md#nginx-proxy-manager). Only 80 and 443 of the proxy are open on
the router, never 8788. The script adds its site to Caddy and takes it away when it stops.

- **A change to the web app** is built by itself: reload the page. **Enter** builds the API again and
  restarts it; if it doesn't compile, the old one keeps running.
- **Passwords** are those of the database, so the ones above. They are in git: whoever has seen the
  repository can sign in as the owner while it runs, so close it when you are done.
- **Telegram** is real for any bot but the seeded one: paste your bot's token in Household settings →
  Channels, then link your chat. Reseeding, or a snapshot, brings the simulated bot back.
- **Mail and WhatsApp** stay simulated: the accounts' addresses are real.
- The page is the built app, without the Dev button. For that button and hot reload on the same data:
  `VITE_HOMY_SERVER=http://localhost:8789 pnpm dev`.

## Fake services

`pnpm server` (and `dev:seed`) start fakes next to the API (`scripts/fakes`, shared with e2e)
and point the server at them. The dev accounts use real-looking addresses, so nothing can reach
the real services:

| Service | Where | |
|---|---|---|
| Outgoing mail (SMTP) | :8783 | every mail Homy sends, readable at http://127.0.0.1:8781/mail (`pnpm dev:mail`) |
| Mailboxes (IMAP) | :8782, password `app-pass` | Olivier's and Gisèle's mail from `seed/mail.ts`. Bills and papers reach their Inbox |
| Telegram Bot API | http://127.0.0.1:8781 | the household's bot. Every member's chat is linked |
| WhatsApp bridge | http://127.0.0.1:8781/bridge | the household's spare phone. Every member's chat is linked |

Control endpoints (`POST /fake/updates`, `/fake/imap/deliver`, `/fake/bridge/link`…) are listed at
the top of `scripts/fakes/http.mjs`. For example, to deliver a new mail to Olivier:

```sh
curl -X POST localhost:8781/fake/imap/deliver -H 'content-type: application/json' \
  -d '{"user":"olivier.bossel@gmail.com","raw":"From: a@b.ch\r\nSubject: Hi\r\n\r\nHello"}'
```

Ports: `DEV_API_PORT` (8787), `DEV_FAKES_PORT` (8781), `DEV_IMAP_PORT` (8782), `DEV_SMTP_PORT`
(8783). A second checkout also names its own database: `HOMY_DEV_DB=homy_dev_x`, and starts the app
with `VITE_HOMY_SERVER` and `VITE_HOMY_DEV_FAKES`. AI settings come from `.env`.

## Keeping it up to date

Git is the truth: `pnpm dev:seed` drops `homy_dev` and `data-dev/` and replays `dev/seed`.
Changes made in the app are lost at the next seed. To keep something, add it to the seed.

- A new app adds `seed/apps/<id>.ts` (a default-exported `Step`) and its line in
  `seed/index.ts`. A new kind of data adds it to the app's step.
- Each step calls the API as a member (`seed.users.gisele.api.post(...)`), with dates from
  `lib/dates.ts` (`day(3)`, `at(-2, "14:30")`, `inMonth(-1, 25)`). Ids for later steps go in
  `seed.ids`.
- New mail goes at the end of a list in `seed/mail.ts`, so existing UIDs don't change.
- PDFs come from `lib/docs.ts` (`invoicePdf`, `letterPdf`), photos from `assets/photos` through
  `photo()` in `apps/photos.ts`. More of them for the library: a line in `apps/photo-library.ts`
  with Picsum ids not used yet (the same picture twice is a duplicate in Photos).

## Guards

- The scripts only ever use the database `homy_dev` (or `HOMY_DEV_DB`, `homy_dev_…`), on the Postgres in `DATABASE_URL`, which
  must be on this computer. `pnpm server:plain` (the API on `.env` as is) keeps `homy` and
  `data/`, and e2e keeps `homy_e2e`.
- `dev:seed` stops a running `pnpm server` itself (it records its pid in `data-dev/server.pid`),
  but refuses while another server holds the dev ports.
- `data-dev/` is ignored by git, and `pnpm clean` leaves it alone. So are the snapshots: files in
  `data-dev-snapshots/`, databases named `homy_dev_snap_<name>`. Delete them from the Dev button,
  which removes both. A snapshot from a newer version may not open on an older checkout.
- Nothing in `dev/` is part of the server, the app or the Docker image.

## The demo family

`dev/demo/` holds the Bakers, an invented English-speaking family, for the website's screenshots. It uses
the same helpers with a database (`homy_dev_demo`), folder (`data-dev-demo/`) and port (8887) of its own,
so the development data stays as it is:

```sh
HOMY_DEV_DATASET=demo pnpm dev:seed
```

See `apps/site/README.md` for how the screenshots are taken.
