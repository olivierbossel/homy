# End-to-end tests

Playwright drives the real app against a real API. Every feature adds its flows here
(see `CLAUDE.md`).

```sh
docker compose up -d db   # Postgres
pnpm e2e                  # starts the API (port 8790, database homy_e2e) and the app if needed
pnpm e2e -- --ui          # interactive
pnpm e2e -- --project=mobile
```

- `scripts/start-api.mjs` creates the `homy_e2e` database if missing and runs the API on it with
  sign-up on and AI off. A server already listening on 8790 is reused (outside CI).
- Each test makes its own household with `household()` in `tests/helpers.ts`, so tests never share
  data and can run in parallel. Seed with the API helpers, then act in the UI as a member with
  `signedIn()`.
- Cover the member side too: private versus Family, a child profile, an app turned off.
- Tests tagged `@mobile` also run on a phone viewport.
