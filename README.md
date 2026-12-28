# Homy

**[homy.space](https://homy.space)**: what it does, how to install it, and the documentation.

A self-hostable home for your household's everyday admin, with an AI assistant you can reach
from the app or from Telegram and WhatsApp. It covers:

- Today: what needs attention now
- Inbox: photograph a bill or forward a PDF, and Homy reads and files it
- Bills, including Swiss QR-bills
- Subscriptions and cancellation deadlines
- Budget and bank accounts (CSV, OFX and camt.053 import, with AI categorisation)
- Documents, with search
- Calendar, with an ICS feed
- Contacts, with vCard import and export
- Shared shopping lists

## Run it

On a Mac, a Windows PC or a Linux desktop, install the **Homy Server** app: it asks a few questions and
runs everything. On a server, use the single `homy-server` program or Docker:

```bash
cd deploy && cp .env.example .env   # set POSTGRES_PASSWORD
docker compose up -d --build        # then open http://<server>:8787
```

See [docs/self-hosting.md](docs/self-hosting.md) for AI, HTTPS, backups and upgrades, and
[docs/channels.md](docs/channels.md) for Telegram and WhatsApp.

## Pieces

- `server/`: the server, in Rust with Axum and Postgres (pgvector). It serves the API, the web
  app, MCP at `/mcp`, and the Telegram and WhatsApp channels.
- `apps/homy/`: the app, in React, Tailwind and shadcn/ui, packaged with Tauri 2 for desktop,
  iOS and Android ([MOBILE.md](apps/homy/MOBILE.md)).
- `apps/server/`: Homy Server, the app that runs the server on a computer without a terminal.
- `packages/core/`: shared React logic (hooks, i18n in EN and FR), ready for a React Native app.
- `integrations/openclaw/`: an optional skill for existing OpenClaw agents.
- `apps/site/`: the website and documentation, [homy.space](https://homy.space).
- `openspec/`: one spec per capability, and the change history.

To help, see [CONTRIBUTING.md](CONTRIBUTING.md). Development: see `CLAUDE.md` (`docker compose up -d db`, `pnpm server`, `pnpm dev`).

## Support and licence

Homy is free. [A donation](https://homy.space/donate/) helps to keep it going.

[Apache License 2.0](LICENSE).
