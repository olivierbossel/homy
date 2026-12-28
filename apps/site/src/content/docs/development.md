You need [Rust](https://rustup.rs) (stable), [Node](https://nodejs.org) 24 or newer, [pnpm](https://pnpm.io), and Docker for the database.

## Run it

```sh
git clone https://github.com/olivierbossel/homy && cd homy
pnpm install
docker compose up -d db     # Postgres with pgvector, on port 5433
pnpm dev:seed               # builds the server, fills it with example data, and keeps it running
```

In a second terminal:

```sh
pnpm dev                    # the app, on http://localhost:7420
```

The first build of the server takes a few minutes. After that, `pnpm server` starts it again with the same data, on port 8787.

## The example household

The data in `dev/seed` goes through the same API as the app: bank statements are imported, photos analysed and mail read. Mail, Telegram and WhatsApp are fakes on your own computer, so nothing leaves it. `dev/README.md` lists the accounts and what is inside.

As the owner of that household you get a **Dev** button in the app. It opens a tab as any member, pretends that a service is down, sends fake messages, and saves snapshots of the data to come back to.

There is a second, invented household for screenshots:

```sh
HOMY_DEV_DATASET=demo pnpm dev:seed
```

It has its own database, folder and ports, so it runs beside the first one.

## Everyday commands

| Command | What it does |
| --- | --- |
| `pnpm dev` | The app in the browser |
| `pnpm server` | The server, on the example data |
| `pnpm server:plain` | The server with your own `.env` and real services |
| `pnpm tauri dev` | The desktop app |
| `pnpm gen:api` | The TypeScript client, after you change a route |
| `pnpm lint`, `pnpm typecheck` | Style and types |
| `pnpm --filter @homy/site dev` | This website, on port 7430 |
| `pnpm clean` | Frees the disk space that builds take |

For the iPhone and Android apps, see [Homy on phones](/docs/phones/).
