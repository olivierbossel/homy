# Self-hosting Homy

Homy runs as one container (the API plus the web app) next to PostgreSQL. A Raspberry Pi 4/5, a
NAS that runs Docker, a small VPS or an old laptop are all enough.

## Requirements

- Docker with the Compose plugin, on `linux/amd64` or `linux/arm64`.
- About 1 GB of RAM for Homy and Postgres. Add 8 GB or more if you run AI locally with Ollama.
- Disk space for your documents and photos.

## Install

```bash
git clone <your copy of homy> homy && cd homy/deploy
cp .env.example .env
# Edit .env: set POSTGRES_PASSWORD to a long random string, e.g.
#   openssl rand -base64 32
docker compose up -d --build
```

Open **http://<your-server>:8787**. The first person to register creates the household, becomes
its owner and administers the installation. Other family members join with an invite link from
**Settings → Members**. Open registration stays off unless `HOMY_ALLOW_SIGNUP=true`.

One installation can host several households, each with its own apps, members, files and chat bot.
People create or join one from the household switcher. Admins manage the installation from
**Installation** in the user menu: they see every household and user (sizes and counts, never what's
inside), choose who can sign up and who can create households, and can delete a household.

To use a prebuilt image instead of building on the server, set `HOMY_IMAGE` in `.env`, for
example `ghcr.io/<owner>/homy:1.0`. The image is published by `.github/workflows/docker.yml` on
version tags.

## AI

Homy reads scanned bills, sorts transactions, searches documents and answers in the assistant.
Pick one provider:

- **Claude (Anthropic)**: the best quality, and the default. Create an API key in the Anthropic
  Console and either set `ANTHROPIC_API_KEY` in `.env` or paste the key in **Settings → AI**.
- **Ollama (local)**: everything stays at home. Start it with
  `docker compose --profile ollama up -d`, pull the models with
  `docker compose exec ollama ollama pull llama3.2-vision` and
  `docker compose exec ollama ollama pull nomic-embed-text`, then pick Ollama in
  **Settings → AI** with the URL `http://ollama:11434`.
- **Off**: Homy works without AI. You then fill in scanned items yourself.

## HTTPS and remote access

Use HTTPS for anything reachable outside your home network. You also need it for the WhatsApp
channel and for phones away from home. The options:

- **Built-in Caddy:** point a domain at your server, set `HOMY_DOMAIN=homy.example.org` in
  `.env`, open ports 80 and 443, and run `docker compose --profile https up -d`. Certificates
  are automatic.
- **Your own reverse proxy** (Traefik, nginx, Nginx Proxy Manager, a Synology reverse proxy):
  forward to `http://<server>:8787`. Allow request bodies of at least `HOMY_MAX_UPLOAD_MB`
  (50 MB by default).
- **Without opening ports:** use Tailscale (with Tailscale Funnel for WhatsApp) or a Cloudflare
  Tunnel.

## Apps

- **Browser:** open your Homy address.
- **Desktop (macOS, Windows, Linux) and mobile (iOS, Android):** build them from `apps/homy`
  (see `apps/homy/MOBILE.md`). On first launch, enter your Homy address.
- **Telegram and WhatsApp:** see [channels.md](channels.md).
- **Other agents** (Claude Desktop, OpenClaw…): create a token in **Settings → Agents & API
  tokens** and connect to `https://<your-homy>/mcp`.

## Backups

`deploy/backup.sh` writes one archive with:
- the database (`pg_dump`)
- every stored file
- your `.env`

It keeps the newest 14 archives in `deploy/backups/`; change this with `BACKUP_DIR` and
`BACKUP_KEEP`.

```bash
./backup.sh
# nightly at 03:15:
# 15 3 * * *  cd /opt/homy/deploy && ./backup.sh >> backups/backup.log 2>&1
```

The archive contains your `.env` with its secrets, so store copies somewhere safe, off the
server: a NAS, another disk, or an encrypted cloud bucket (`rclone`, `restic`).

To restore:

```bash
./restore.sh backups/homy-backup-20261222-031500.tar.gz
```

This replaces the current data with the archive and restarts Homy. Test a restore once on a
spare machine, so you know it works before you need it.

With S3 storage (`HOMY_S3_*`), the files live in the bucket. The archive then only holds the
database, so back up the bucket with your provider's tools.

## Upgrades

```bash
cd homy && git pull
cd deploy && ./backup.sh && docker compose up -d --build
```

Database migrations run automatically when Homy starts. To go back, restore the backup taken
before the upgrade, with the previous version.

## Configuration reference

| Variable | Default | |
| --- | --- | --- |
| `POSTGRES_PASSWORD` | (required) | Database password (compose builds `DATABASE_URL` from it). |
| `DATABASE_URL` | set by compose | Postgres with pgvector. |
| `HOMY_PORT` | `8787` | Host port (compose). |
| `HOMY_BIND` | `0.0.0.0:8787` | Listen address inside the container. |
| `HOMY_DATA_DIR` | `/data` | Local files and runtime data. |
| `HOMY_WEB_DIR` | `/app/web` | Built web app; unset to serve the API only. |
| `HOMY_ALLOWED_ORIGINS` | the app origins | Extra origins allowed to call the API (CORS). |
| `HOMY_ALLOW_SIGNUP` | `false` | Allow registration without an invite, until an admin sets it in **Installation**. |
| `HOMY_ADMIN_EMAILS` | none | Comma-separated emails made installation admins when they register or sign in. |
| `HOMY_MAX_UPLOAD_MB` | `50` | Largest upload. |
| `HOMY_AI_PROVIDER` | `claude` | `claude`, `ollama` or `off` (households can override). |
| `HOMY_AI_MODEL` | provider default | Model name. |
| `ANTHROPIC_API_KEY` | | Server-wide Claude key. |
| `HOMY_OLLAMA_URL` | `http://localhost:11434` | Ollama address. |
| `HOMY_EMBED_MODEL` | `nomic-embed-text` | Embeddings model (Ollama). |
| `HOMY_S3_BUCKET`, `HOMY_S3_REGION`, `HOMY_S3_ENDPOINT`, `HOMY_S3_ACCESS_KEY_ID`, `HOMY_S3_SECRET_ACCESS_KEY` | | Store files in S3-compatible storage. |
| `HOMY_TELEGRAM_API` | `https://api.telegram.org` | Telegram Bot API server. |
| `HOMY_WHATSAPP_API` | `https://graph.facebook.com/v21.0` | WhatsApp Graph API. |
| `RUST_LOG` | `info` | Log level. |

## Troubleshooting

- **`docker compose logs -f homy`** shows what the server is doing.
- **The page loads but login fails from another device:** use the server's LAN address, not
  `localhost`.
- **Scans stay "Reading…":** check Settings → AI → Test. With Ollama, make sure both models are
  pulled.
- **Telegram bot doesn't answer:** check the logs for `telegram`. Only one Homy can poll a given
  bot token at a time.
