Homy has four kinds of tests. While you work, run only those your change can break. The whole suite runs on `main`.

| Kind | Command | Where |
| --- | --- | --- |
| Style and types | `pnpm lint`, `pnpm typecheck`, `pnpm server:lint` | everywhere |
| Unit tests | `pnpm test` | beside the code |
| Server tests | `pnpm server:related` | `server/crates/homy-api/tests/it/` |
| Every server check, and the API client | `pnpm server:check` | |
| Browser tests | `pnpm e2e:related` | `e2e/tests/` |

`related` means that a script looks at the files your branch changes and picks the tests that cover them. Add `--list` to see which ones, and which file asked for each.

## Server tests

They call the real routes on a real database, one per test. Postgres has to be running:

```sh
docker compose up -d db
pnpm server:related
```

A new area gets its own file, and a `mod` line in `main.rs`: all of them build into one program, which keeps builds short.

Always test the other side: another household gets 404, a member without access gets 404, and so does everyone when the app is off.

## Browser tests

Playwright drives the real app against a real server, on its own ports and database, so it never touches your example data.

```sh
pnpm e2e:related
pnpm e2e -- --ui         # interactive
```

Each test makes its own household with the helpers in `e2e/tests/helpers.ts`, so tests don't share data and can run at the same time. Cover the main flow as an adult and as a child, with the mouse and with the keyboard.

`e2e/README.md` has the details, and `WORKFLOW.md` says how a change goes from start to end.

## Phones

The code that backs up photos on iPhone and Android has its own tests: see [Homy on phones](/docs/phones/).
