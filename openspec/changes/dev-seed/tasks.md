## 1. Fakes
- [x] 1.1 Move the e2e fakes to `scripts/fakes/{imap,smtp,http}.mjs`; `e2e/scripts/start-api.mjs` uses them
- [x] 1.2 Options for dev: IMAP password, bot name, saved bridge links and outbox, `/mail` page, `/fake/` prefix

## 2. Scripts
- [x] 2.1 `scripts/dev-server.mjs`: `homy_dev`, `data-dev/`, fakes, mailboxes from `dev/seed/mail.ts`
- [x] 2.2 `scripts/dev-seed.mjs`: guards, drop and recreate, start, seed, wait for jobs
- [x] 2.3 `pnpm dev:server`, `dev:seed`, `dev:mail`; `/data-dev/` in `.gitignore`

## 3. Dataset
- [x] 3.1 `dev` workspace package (typechecked); `lib/` api, dates, pdf, docs, mail, exif, camt
- [x] 3.2 Users and household (invites, child profile, Parents space, preferences)
- [x] 3.3 Steps: contacts, calendar, money, documents, photos, shopping, chores
- [x] 3.4 Core: inbox, storage (folder NAS + WebDAV when running), mail connections, Telegram and WhatsApp
- [x] 3.5 Photos (Unsplash, credits) with generated EXIF

## 4. Server
- [x] 4.1 `HOMY_MIN_PASSWORD_LENGTH` (config, `auth::register`, docs/self-hosting.md, integration test)

## 5. Docs and checks
- [x] 5.1 `dev/README.md`, `CLAUDE.md` rule, `e2e/README.md`
- [x] 5.2 Seed twice on an empty database; sign in as each member; outbox shows the invitation
- [x] 5.3 e2e specs using the fakes pass (channels, connections, mail)
