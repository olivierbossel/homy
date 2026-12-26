## Fakes
- [x] Dev API (`scripts/fakes/dev.mjs`): status, sessions, member state, send, mail, WhatsApp scan
- [x] Chat history, files of any type, delivered mail kept across restarts

## App
- [x] Simulated session and `deviceStorage`
- [x] Dev button, simulated strip, WhatsApp, Telegram and mail devices
- [x] Build check: nothing of `src/dev` in `dist/`

## Data and docs
- [x] Seed links both channels for every member; `dev/README.md`, `.env.example`, `CLAUDE.md`

## Tests
- [x] Unit tests: storage areas, message markup, origin and host checks
- [x] End-to-end tests in `e2e/tests/dev-tools.spec.ts`
