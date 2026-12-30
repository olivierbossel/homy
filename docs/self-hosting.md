# Self-hosting Homy

There are three ways to run it: the **Homy Server app** for a computer you sit at
([Install the Homy Server app](#install-the-homy-server-app)), the program alone for a machine without
a screen, or Docker.

Homy is one program, `homy-server`, with its database and the web app inside. Download it, run
it, open the page. A Raspberry Pi 4/5, a NAS, a small VPS, an old laptop or a Mac mini are all
enough. If you prefer containers, the same server also runs with Docker next to a PostgreSQL
container ([Install with Docker](#install-with-docker)).

## Requirements

- Linux (x86-64 or arm64, glibc 2.35 or newer: Debian 12, Ubuntu 22.04, Fedora, RHEL 9,
  Raspberry Pi OS 12), macOS 14 or newer on Apple silicon, or Windows 10/11 on x86-64. Docker: `linux/amd64` or `linux/arm64`.
- About 1 GB of RAM, with online AI or without. To run a language model on the server itself, 16 GB or
  more ([Language models on this server](#language-models-on-this-server)).
- Disk space for your documents and photos, plus room for a database backup before each update.
- Optional, for some media: `heif-convert` (iPhone HEIC photos), `ffmpeg` (videos), `pdftoppm`
  (PDF previews).

## Install the Homy Server app

For a Mac, a Windows PC or a Linux desktop, without a terminal. Download it from the releases page
(`.dmg` for macOS, `.exe` for Windows, `.deb` or `.AppImage` for Linux), install it and open it. It asks where to
keep the data, which port to use, who can connect, and whether to start with the computer, then opens
the browser to create your household.

- **Closing the window leaves Homy running**, with an icon in the menu bar or tray. **Quit and stop
  Homy**, in that icon's menu, stops it.
- The window shows a QR code and the addresses for the apps. **More** holds the options, the logs and
  the backups.
- If the server crashes, it starts again by itself, up to three times in a row. The window then shows
  what it said last; **More → Logs** has the rest, also from before a restart.
- **More → Backups** makes a backup, and lists those that are there: check one, restore it or delete
  it. They go in `backups/` in the data folder until you choose another one. Choose a folder on another
  disk: a backup on the same disk is lost with it. Backups are made when you ask, not on a schedule.
- **Updates**: the window says when there is a new version, and installs it when you agree. In the
  options, **Install updates by itself** does so once nobody has changed anything for 10 minutes. With
  the `.deb`, download the new one and install it over the old one. The database is backed up before
  an update changes it.
- It runs while you are logged in, and the computer has to stay awake: turn its automatic sleep off.
  For a machine that nobody logs in to, use the single binary as a service instead.
- It holds the same `homy-server` and uses the same `homy.toml` as below, so everything on this page
  applies. Choosing another data folder uses that folder; nothing is moved. To move your data, quit
  Homy, move the folder yourself, then choose it in the options.

On macOS and Windows, the first start shows the same messages as the single binary below.

## Install the single binary

Download `homy-server-<version>-<platform>.tar.gz` (`.zip` for Windows) and `SHA256SUMS` from the
releases page, then:

```bash
sha256sum --check --ignore-missing SHA256SUMS     # macOS: shasum -a 256 --check --ignore-missing SHA256SUMS
tar -xzf homy-server-*.tar.gz && cd homy-server-*/
./homy-server setup      # asks where to keep the data, the port, who can connect…
./homy-server
```

Open **http://<your-server>:8787**. On first start Homy creates its database in
`HOMY_DATA_DIR/postgres/`. That database can't be reached from the network: only Homy uses it, through
a socket in that folder (on Windows, a port that only this computer can connect to), with a
generated password stored next to it (readable by its owner only).
Everything Homy keeps is in `HOMY_DATA_DIR`: the database, the files, the server key and the
backups made before updates.

Run it as a regular user, never as root (Postgres refuses). Only one server runs on a data folder
at a time; a second one stops with a message.

On macOS, a downloaded program is blocked until you allow it:
`xattr -d com.apple.quarantine homy-server`.

On Windows, unpack the `.zip` and run the same commands in PowerShell, from that folder:

```powershell
.\homy-server.exe setup
.\homy-server.exe
```

The first start may show two Windows messages: SmartScreen, because the program isn't signed (**More
info → Run anyway**), and the firewall, where you allow **private networks**. Language models don't
run on a Windows server yet; the small models (search, faces, text in photos) do.

### Options

`homy-server setup` asks the questions and writes the answers to `homy.toml`. Run it again to change
them, then restart the server. Every option can also be given on the command line or in the
environment. The first place that has one wins: command line, environment (and `.env`),
`homy.toml`, default.

| Option | Variable | Default | |
| --- | --- | --- | --- |
| `--data-dir` | `HOMY_DATA_DIR` | `./data` | The folder Homy keeps everything in. |
| `--port` | `HOMY_BIND` | `8787` | The one port for browsers and apps. |
| `--listen` | `HOMY_BIND` | `network` | Who can connect: `network`, `computer` (only this one), or an address. |
| `--name` | `HOMY_NAME` | the computer's name | What the apps call this server. |
| `--discovery` | `HOMY_DISCOVERY` | `on` | Let the apps find it on the home network. |
| `--tunnel` | `HOMY_REMOTE_TUNNEL` | `off` | Let the apps reach it from anywhere, until an admin sets it. |
| `--public-url` | `HOMY_PUBLIC_URL` | none | Its address on the internet, until an admin sets it. |
| `--database-url` | `DATABASE_URL` | built in | Your own PostgreSQL. |
| `--update-backups` | `HOMY_UPDATE_BACKUPS` | `5` | Database backups kept before updates. |

`homy.toml` is in `~/.config/homy/` on Linux, `~/Library/Application Support/Homy/` on macOS and
`%APPDATA%\Homy\` on Windows. `--config <file>` or `HOMY_CONFIG` names another one. It holds the
options by name, and any other variable of the [reference](#configuration-reference) under `[env]`:

```toml
data-dir = "/srv/homy"
port = 8787
listen = "network"

[env]
HOMY_SMTP_URL = "smtps://user:password@smtp.example.com:465"
```

### One port

Browsers, the apps, files, calendar sync and assistants all use the one port, 8787 unless you choose
another. It is the only one to allow in a firewall or to forward. Two optional features use UDP, with
nothing to open: finding the server on the home network (mDNS, 5353) and the tunnel.

### Found by the apps

The server announces itself on the home network (`_homy._tcp`) with its name, port, version and a
random id, never the name of a household. `--discovery off` stops it. Networks that separate their devices
(guest Wi-Fi, some mesh systems) block it: type the address in the app instead.

### Run it as a service

Linux, with systemd (the unit file is in the archive):

```bash
sudo useradd --system --create-home --home-dir /var/lib/homy homy
sudo install -m 755 homy-server /usr/local/bin/
sudo cp homy.service /etc/systemd/system/
sudo mkdir -p /etc/homy && sudo touch /etc/homy/homy.env   # settings, one VAR=value per line
sudo systemctl enable --now homy
journalctl -u homy -f
```

macOS, with launchd: copy `ch.homy.server.plist` to `~/Library/LaunchAgents/`, set the paths in it,
then `launchctl load ~/Library/LaunchAgents/ch.homy.server.plist`.

When the service stops, Homy finishes the requests in progress, then stops its database
cleanly. After a crash or a power cut the database recovers on the next start. If the database
stops on its own while Homy runs, Homy exits and the service manager starts both again.

### Your own PostgreSQL

Set `DATABASE_URL` to use a PostgreSQL 17 with the `vector` (pgvector), `pgcrypto` and `pg_trgm`
extensions instead of the built-in database. The server then never starts its own.

## Install with Docker

```bash
git clone https://github.com/olivierbossel/homy && cd homy/deploy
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

Docker's own network doesn't pass announcements on, so the apps don't find this server by themselves:
type its address in the app. On Linux, `network_mode: host` for the `homy` service makes it visible.

To use a prebuilt image instead of building on the server, set `HOMY_IMAGE` in `.env`, for
example `ghcr.io/<owner>/homy:1.0`. The image is published by `.github/workflows/docker.yml` on
version tags.

## AI

Homy does what it can on its own server from the start. **Household settings → AI** lists what it does, and the
household owner or an admin chooses where each is done: without AI, on this server, or online.

| | Without AI | On this server | Recommended online |
|---|---|---|---|
| Visual analysis of photos | names, places, dates | TinyCLIP (default) | OpenAI |
| Faces | – | InsightFace (default) | never online |
| Photo descriptions | place, date, people (default) | a language model | OpenAI |
| Text in scans | text already in PDFs | PaddleOCR (default) | Claude |
| Reading bills and documents | Swiss QR-bills, simple rules (default) | a language model | Claude |
| Document search | words | Multilingual E5 (default) | OpenAI |
| Sorting transactions | rules, known shops (default) | a language model | Claude |
| Translation | – | a language model | Claude |
| Assistant | – | a language model | Claude |
| Voice | members write | Whisper small (default) | OpenAI |

- **Providers**: add as many as you like.
  - **Claude (Anthropic)**: the best quality. Create an API key in the Anthropic Console.
  - **OpenAI**: an API key from platform.openai.com. The address can point to Azure or a proxy.
  - **Ollama (local)**: not needed to run AI at home, since Homy runs language models itself (below);
    for those who have it already, or want one of its models. Start it with
    `docker compose --profile ollama up -d`, pull the models with
    `docker compose exec ollama ollama pull llama3.2-vision` and
    `docker compose exec ollama ollama pull nomic-embed-text`, then add it with the address
    `http://ollama:11434`.
  - **OpenAI-compatible server**: LM Studio, vLLM, LocalAI, Mistral, OpenRouter… Give its API
    address (for example `http://localhost:1234/v1`), a model, and a key if it asks for one.

  Keys are encrypted with the server key (see Storage) and never shown again.
  After you add one, Homy asks what to use it for; nothing changes until you confirm.
- **A provider for the whole server**: what `HOMY_AI_PROVIDER` and its key set up. Reading
  documents, document search, sorting, translation and the assistant use it until a household chooses otherwise.
  Photos are not sent to it unless a household chooses so.
- **Models on this server**: open models that run on the server's CPU with ONNX Runtime, so files
  read with them never leave it. At its first start the server downloads the ones households use
  by default, about 700 MB in `$HOMY_DATA_DIR/models`: TinyCLIP for photo search, tags and
  documents among photos (24 MB), InsightFace buffalo_l for faces (191 MB), PaddleOCR to read
  scans (96 MB, Latin script: French, German, Italian, English…), Multilingual E5 small to search
  documents by meaning (135 MB) and Whisper small to understand speech (252 MB). Until they are there, these features work the simple way, and the server keeps trying if it has no internet. Set
  `HOMY_MODEL_AUTO_DOWNLOAD=off` to download nothing by itself. An installation admin downloads
  others (CLIP, 606 MB; InsightFace buffalo_s, a lighter one for faces, 16 MB) and deletes any of them in
  **Installation → Models**; a deleted default stays deleted. The InsightFace models are licensed
  for non-commercial use only: delete them if Homy serves a business.
- **Text in scans**: with PaddleOCR (the default), scans, photos of
  paper and scanned PDFs are read on the server, so they are searchable with no provider at all;
  what reads bills and documents then only gets their text. Scanned PDFs are turned into page
  images with `pdftoppm` (poppler-utils, in the Docker image). Set to an
  online service, that service transcribes them; without AI, the provider that reads documents gets
  the images itself.
- **Reading bills and documents without AI**: a Swiss QR-bill in a photo is read exactly. For the rest,
  simple rules (French and English) suggest what the document is, who sent it, the amount, the due
  date and the IBAN. They are guesses: nothing is filed, paid or added until a member checks it.
- **Searching documents**: each document's text is cut into passages of about 1,000 characters.
  Search matches words in all of them and their meaning, across languages ("rent" finds a
  "contrat de bail"), and shows the passage that matched. When you choose another model to search
  with, the documents are prepared again for it in the background; until then they are found by their
  words. With an online service, that sends it the text of all your documents. The assistant reads documents through the same passages and cites
  them. Documents added before this version are cut into passages once, in the background,
  without any AI reading.
- **Translation**: members translate the text of a document from the document or its menu, to twelve
  languages. It is made in the background, in parts, at most 60,000 characters (about 20 pages), and
  kept beside the original for everyone who can see the document. Each one counts as a document read
  with AI in the member's monthly limit. Exports (`.homy`) leave translations out.
- **Voice**: members speak to the assistant with its microphone button, or send it voice messages in
  Telegram and WhatsApp. Recordings (five minutes at most) are written down and never stored. With
  an OpenAI-compatible server, Homy asks for the model `whisper-1`. Browsers only give the microphone to
  pages at an `https` address: see Remote access. The model takes about 400 MB of memory while it is in
  use, and leaves it after five minutes.
- **Faces** are biometric data: Homy only analyses them with models on this server. The owner turns
  them off in Settings → AI, and each member can opt out. Face features never leave the server,
  deleting a photo deletes its faces, and the owner can delete every face and person at once in
  **Settings → AI → Photo analysis**.
- **Photo analysis** runs in the background as photos arrive. When a choice changes, photos already
  there are analysed again in batches; **Settings → AI** shows how far it has come.
- **Places** need no AI: the server reads the GPS position of photos and videos and names the
  nearest town from a built-in list (GeoNames cities of 1,000 people or more, licensed
  CC BY 4.0, see `server/crates/homy-core/data/README.md`). No position is sent anywhere.
- **No AI at all**: choose "Without AI" or "Off" everywhere. You then fill in scanned items yourself.

### Which models?

**Installation → Models** starts with what the server has and the one language model worth downloading for
it, then lists every model by what it is for. The small ones Homy uses by default come by themselves. You only
need another in two cases:

- **A language model**, for the assistant, reading bills, sorting transactions, translation and photo
  descriptions without an online service. Take the one marked *Recommended for this server*: Gemma 4 E4B
  from about 16 GB of memory, Qwen3.5 4B from about 12 GB. The larger ones did no better on Homy's tasks.
- **InsightFace buffalo_s**, if the server is slow or short of space. Of 600 pairs of photos of one person
  it recognised 507, and the default 565. Neither took two people for one in 600 other pairs. Households
  that had faces before buffalo_l became the default keep buffalo_s. Changing the model reads all photos
  again in the background: people keep their names and your corrections, and members who keep out of face
  recognition stay out. If someone keeps out, delete the former model only once *Photo analysis* has gone
  through every photo: until then it is what recognises them. Without it, Homy drops every new face it
  can't match to someone it knows, and those faces are not looked for again.

CLIP ViT-B/32 names animals a little better than the default, but took 33 of 58 ordinary pictures for
documents. **Compare** shows all results, how they were measured, and what they don't tell.

### Language models on this server

The assistant, reading bills and documents, sorting transactions, translation and photo descriptions
take a language model. Homy runs one itself, with nothing to install: choose **On this server** for one of
them in **Household settings → AI**. The list shows what the server has (processor, memory, graphics
card), which model is recommended for it, and for each one its download size, the memory it takes and
whether it will be slow. Homy then downloads the model and, the first time, the program that runs it
([llama.cpp](https://github.com/ggml-org/llama.cpp), about 30 MB). Starting a download takes an
installation admin; other households choose among the models already there.

- **Memory**: a model is in memory only while it works, and for five minutes after. One runs at a time:
  use the same for everything, or they take turns, and each turn starts with loading one. Homy keeps
  4 GB for the system, the database and itself, and doesn't offer what doesn't fit in the rest.
- **Speed**: once the model is there, Homy times it on a sample bill and shows the result. Apple silicon
  and graphics cards are much faster than an ordinary processor.
- **Graphics cards**: on Linux, Homy uses one through Vulkan when it may open `/dev/dri`. In Docker, add
  this to the `homy` service in `deploy/compose.yml`, with the group that owns `/dev/dri/renderD128`
  on the host (`stat -c %g /dev/dri/renderD128`):

  ```yaml
      devices: ["/dev/dri:/dev/dri"]
      group_add: ["992"]
  ```

  For CUDA or ROCm, build llama.cpp and give the path of its `llama-server` in `HOMY_LLAMA_SERVER`.
- **Docker on a Mac** can't use the Mac's graphics processor. Run the single binary there instead.
- **Older systems**: the program needs glibc 2.38 on arm64 (Debian 13, Ubuntu 24.04) and 2.34 on x86-64.
  The Docker image has what it needs. Elsewhere, `HOMY_LLAMA_SERVER` works too.
- **Quality**: these models are smaller than the online ones. They read and sort well, but the assistant
  makes more mistakes: check what it says it did.

On a server without internet access, put the model files somewhere the server can read and point
`HOMY_MODEL_CATALOG` to a catalog listing them (same format as
`server/crates/homy-models/src/catalog.json`; file sources may be paths relative to the catalog). Its `runner` section lists the
llama.cpp archives; without internet, give copies of them there, or set `HOMY_LLAMA_SERVER`.

## HTTPS and remote access

**Installation → Remote access** shows how members reach Homy right now, sets everything below,
and checks that it works. At home, the apps and browsers reach the server on your network with
nothing to set up. Away from home there are two ways, and you can use both.

### Homy apps from anywhere: the built-in tunnel

Turn on the tunnel (or set `HOMY_REMOTE_TUNNEL=on`). The server then runs an
[iroh](https://www.iroh.computer) endpoint, and the desktop and mobile apps reach it from
anywhere: directly when they can (even through most routers), through a relay otherwise. You don't
open ports or set up a domain.

- **Pairing:** apps signed in at home learn the pairing code by themselves and use it once they
  leave your network. To connect a new app from outside, scan the QR code shown in Remote access, or
  paste its pairing code in the app's first screens.
- **Relays:** by default, the free public relays run by n0, the makers of iroh. They pass
  traffic along only when a direct connection fails. Traffic is end-to-end encrypted between the
  app and your server, so a relay can't read it. They are shared and limited in bandwidth: for
  heavy use, run your own [`iroh-relay`](https://github.com/n0-computer/iroh/tree/main/iroh-relay)
  and enter its address (or set `HOMY_IROH_RELAY=https://relay.example.org`). "No relay"
  (`HOMY_IROH_RELAY=off`) keeps everything off third parties: apps then reach Homy only on your
  network or through a port you open.
- **Limits:** browsers can't use the tunnel. Phone backup through it runs while the app is open;
  in the background, it needs your home network or a domain.
- The tunnel's key is `iroh.key` in `HOMY_DATA_DIR` (backups include it), so the pairing code
  stays the same across restarts.

### Browsers and other services: your own domain

Point a domain at your server, put HTTPS in front of Homy, and enter the domain in Remote access
(or set `HOMY_PUBLIC_URL`). Homy uses it for sign-in redirects (Google, Microsoft), invitation
links and calendar subscriptions. You need it for browsers away from home, the WhatsApp channel,
and agents outside your home through MCP. **Check** calls the address from the server: it tells
you whether the DNS record, the HTTPS connection or the proxy is what's missing.

- **nginx:** Remote access writes the server block for your domain (`client_max_body_size` for
  videos and imports, streaming, forwarded headers). Get a certificate with
  `certbot certonly --nginx -d <domain>`, save the block in `sites-available`, enable it and
  reload nginx. If nginx runs on another machine, forward to `http://<server>:8787`.
- **Built-in Caddy:** open ports 80 and 443, run `docker compose --profile https up -d`, and
  either set `HOMY_DOMAIN=homy.example.org` in `.env` or just enter the domain in Remote access:
  Caddy gets a certificate on demand, and Homy allows it only for that domain
  (`/api/remote/tls-ask`).
- **Nginx Proxy Manager:** see [below](#nginx-proxy-manager).
- **Another reverse proxy** (Traefik, a Synology reverse proxy): forward to
  `http://<server>:8787`. Allow request bodies of at least `HOMY_MAX_VIDEO_MB` (1 GB by default),
  or `HOMY_MAX_UPLOAD_MB` (50 MB) if you don't add videos.
- **Without opening ports:** a Cloudflare Tunnel, or Tailscale Funnel, gives Homy a public HTTPS
  address. Then enter that address in Remote access.

### Nginx Proxy Manager

One proxy host is enough: the web app, the apps, files, calendar sync and `/mcp` share the port.

- **Details:** your domain, scheme `http`, Homy's address on your network and port 8787. Turn
  **Websockets Support** on. Leave **Cache Assets** off, and **Block Common Exploits** too: it can refuse
  sign-in links. Keep the access list on **Publicly Accessible**: a second password prompt would stop the
  apps, calendar sync and agents.
- **SSL:** a Let's Encrypt certificate, **Force SSL** and **HTTP/2 Support**.
- **Advanced**, for videos, imports and streamed answers:

```nginx
client_max_body_size 0;
proxy_request_buffering off;
proxy_buffering off;
proxy_read_timeout 1h;
proxy_send_timeout 1h;
```

On your router, forward ports 80 and 443 to the proxy only, never Homy's own port.

## Telegram and WhatsApp

Members chat with Homy from Telegram or WhatsApp: see [channels.md](channels.md) for the steps
admins and members follow in the app. Telegram needs nothing on the server.

### WhatsApp

WhatsApp has two options. Meta's **Business API** needs HTTPS (above) and a Meta developer
account, nothing on the server. The **spare phone** option, which most households find easier,
needs the WhatsApp bridge next to Homy: a small service
([`integrations/whatsapp-bridge`](../integrations/whatsapp-bridge/README.md)) that links a spare
WhatsApp number as a device, the way WhatsApp Web does. One bridge serves every household of the
installation. It is unofficial: WhatsApp may block a number it suspects of automation, so
households should use a spare number.

With Docker, add a shared secret to `.env` and start the `whatsapp` profile:

```sh
echo "HOMY_WA_BRIDGE_SECRET=$(openssl rand -hex 24)" >> .env
docker compose --profile whatsapp up -d
```

Compose sets `HOMY_WA_BRIDGE_URL=http://whatsapp-bridge:8080` for Homy and keeps the bridge on
the internal network. Admins then see **With a spare phone** under Household settings → Channels →
WhatsApp.

With the single binary, run the bridge with Docker or build it (`go build` in
`integrations/whatsapp-bridge`, Go 1.26 and a C compiler), and set on both sides:

| | Homy | Bridge |
| --- | --- | --- |
| The shared secret (16 characters or more) | `HOMY_WA_BRIDGE_SECRET` | `HOMY_WA_BRIDGE_SECRET` |
| Where the other one listens | `HOMY_WA_BRIDGE_URL=http://127.0.0.1:8080` | `HOMY_URL=http://127.0.0.1:8787` |

Keep the bridge off the internet: only Homy calls it. Its data folder (`/data` in the container)
holds the linked devices' keys: back it up like a secret, or households link their phone again.

## Apps

- **Browser:** open your Homy address.
- **Desktop (macOS, Windows, Linux) and mobile (iOS, Android):** build them from `apps/homy`
  (see `apps/homy/MOBILE.md`). On first launch, enter your Homy address, or the pairing
  code from Installation → Remote access to reach it from anywhere.
- **Telegram and WhatsApp:** see [channels.md](channels.md).
- **Other agents** (Claude Desktop, OpenClaw…): create a token in **Settings → Agents & API
  tokens** and connect to `https://<your-homy>/mcp`.

## Videos

Photos keeps videos and Live Photos too. The Docker image includes ffmpeg, which makes each
video's poster and, for HEVC videos (iPhone) that most browsers can't play, an H.264 copy. If you
run Homy outside Docker, install ffmpeg (Debian: `apt install ffmpeg`). Without it, videos are
still kept and downloadable, but get no poster and only play where the browser can.

Videos play from links signed by the server that work for 6 hours, so a `<video>` player can
read them in parts.

### Share outside the household

**Share…** in the menu of a file, a folder, a document, an album, an address book or a calendar offers
**By link**: a link that shows it to anyone who has it, without an account. You choose how long the
link works, a password and whether visitors can download. Visitors see the name you give the link, or
else the item's.

- Files and documents: **Allow changes** lets visitors edit them and, in a folder, add, rename and
  delete files. Earlier versions are kept, and deleted files go to the Trash.
- Albums: the link opens the albums inside too. You can remove where the photos were taken, and let
  visitors add photos: theirs wait in the album and in the Inbox until someone who can edit it accepts them.

**By email** sends a link from Homy. It shows once the server has `HOMY_SMTP_URL` and a public address.
Find, change and stop your links in the same window, or open **Shared** in the account menu: it lists
every link you made and everything of yours that others see in Homy.

- Links open away from home only when Homy has a public address (**Admin → Remote access**).
- Removing the location of videos needs ffmpeg. Without it, those videos aren't sent.
- Without downloads, visitors can still save what their browser shows.

## Compressed storage

By default Photos keeps every photo and video as it came in. In Photos → Settings → Household →
Storage, the owner can store them compressed instead: photos as JPEG, WebP or AVIF at a chosen
quality and size, videos as H.264 or H.265. The compressed file **replaces** the original, which
can't be brought back; a file that wouldn't get smaller is kept as it is. Phones still recognise
photos they already backed up, because Homy remembers the original's hash.

JPEG needs nothing else. WebP, AVIF and video compression use ffmpeg with `libwebp`, `libsvtav1`
or `libaom-av1`, `libx264` and `libx265`; the Docker image's ffmpeg has them all. Outside Docker,
choices your ffmpeg can't make are shown as "not on this server" (`ffmpeg -hide_banner -encoders`
lists what it has). WebP and AVIF photos keep no EXIF details.

Photos already in the library are compressed only when the owner asks: the Storage settings show
how much space it would save, and the work runs in the background (the Jobs page).

## Connected storage

A household owner can keep the household's files on their own storage: an SMB share (Windows,
Synology, QNAP, Samba), WebDAV (Nextcloud, most NAS), SFTP, or any S3-compatible bucket. They set
it up in **Settings → Storage** and pick where each kind of data goes: photos, documents, the
inbox, thumbnails, and everything else.

- New files are saved on the Homy server first, then moved to their storage in readable folders,
  one per person and `shared` for the Family space: `Homy/shared/Photos/2026/12/IMG_1234.jpg`,
  `Homy/shared/Photos/Trips/Lisbon/IMG_1300.jpg` for a photo filed in an album,
  `Homy/Ana Keller/Documents/Taxes/2025 return.pdf`. A NAS that
  is asleep or offline only delays the move. While a storage can't be reached, its files can't
  be opened, and Homy checks it again every 10 minutes.
- Renaming a document or moving it to another folder or space renames the file on the storage;
  so does renaming, moving or deleting a photo album.
- Homy never overwrites a file it didn't write: a name already taken gets " (2)".
- The storage's credentials are encrypted with the server key, `HOMY_SECRET_KEY`. If you don't
  set it, Homy creates one in `$HOMY_DATA_DIR/secret.key` on first start. **Back it up:**
  without it, the storages' passwords must be entered again.
- Removing a household leaves the files on its own storages where they are.

### Encryption

- **A whole storage:** turn on "Encrypt files on this storage". Files are stored in the
  [age](https://age-encryption.org) format and named `….age`. Folder and file names stay
  readable. Turning it on or off later re-encrypts or decrypts the files already there.
- **Members' private spaces:** turn on "Encrypt members' private files". Everything members keep
  in their own space is then encrypted wherever it is stored, the Homy server included. New
  private files are never written in the clear.
- Homy holds the keys (sealed with the server key), so photos, search, OCR and the assistant keep
  working. To open files without Homy, export a key (it asks for your password again):

  ```bash
  age -d -i homy-key.txt photo.jpg.age > photo.jpg
  ```

### Existing folders

A NAS often holds years of photos and scans already. In **Settings → Storage → Imported folders**,
an owner imports a folder of a connected storage (`photo/2019`) into Photos or Documents, in the
Family space or a member's.

- Files are indexed where they are: nothing is copied, moved, renamed or encrypted. Homy reads
  them for thumbnails, dates and text; documents keep their sub-folders as folders.
- Homy scans the folder every hour, or on "Scan now": new files are added, changed files are
  processed again, and files gone from the storage leave Homy. A folder that suddenly looks empty
  (an unmounted share) is left as it was.
- Deleting an imported photo or document in Homy only hides it, unless the import is set to also
  delete files on the storage. Removing an import takes its items out of Homy; the files stay.
- Imported documents aren't read by the AI on their own, so a large archive doesn't use up the
  household's AI budget. Their text (PDFs, plain text) is still searchable.
- Hidden files and NAS system folders (`@eaDir`, `#recycle`, `.DS_Store`) are skipped, and so is
  the storage's own Homy folder.

In **Installation → Settings**, an admin chooses who may connect storages (household owners,
only admins, or no one), and whether storages may be on private networks. Turn private networks
off on a server you share with people you don't know, so a household can't use a "storage" to
reach into the server's own network.

Admins can also connect a folder on the server itself (a mounted disk, or an SMB share mounted
on the host) if it is under one of the folders in `HOMY_STORAGE_ROOTS`.

## Calendar accounts
Members can add calendars from other services in **Calendar → New calendar**: an `.ics` link
(read only), any CalDAV server (Nextcloud, iCloud, Fastmail…), Google Calendar and
Microsoft 365 / Outlook. Homy syncs them every 15 minutes, and when someone opens the calendar.
Their passwords and sign-in tokens are encrypted with the server key (`HOMY_SECRET_KEY`).

Google and Microsoft need an OAuth app of your own:
- **Google**: in the Google Cloud console, turn on the *Google Calendar API* and the *CalDAV
  API*. Create an OAuth client of type *Web application* with the redirect URI
  `https://<your homy address>/api/calendar/oauth/callback`. Set `HOMY_GOOGLE_CLIENT_ID` and
  `HOMY_GOOGLE_CLIENT_SECRET`.
- **Microsoft**: in Microsoft Entra, register an app for *accounts in any organizational
  directory and personal Microsoft accounts*, with the same redirect URI (platform *Web*) and the
  delegated permissions `Calendars.ReadWrite`, `User.Read` and `offline_access`. Create a client
  secret, then set `HOMY_MICROSOFT_CLIENT_ID` and `HOMY_MICROSOFT_CLIENT_SECRET`.

Instead of these variables, an installation admin can register the clients in
**Installation → Email sign-in**; mail and calendars then share them. Register both redirect
URIs (`/api/mailboxes/oauth/callback` and `/api/calendar/oauth/callback`) and turn on the
calendar APIs and permissions above. When `HOMY_PUBLIC_URL` is set, it is the address used in
the redirect URI.

Without either, Google and Microsoft show as "Not set up on this server". Microsoft events that
changed one occurrence of a repeating event keep the series' time in Homy.

## Invitations and meeting links
Members add guests to an event: household members get the invitation in Homy (and on their
devices), other people get an email with the event attached (`.ics`) and a link to answer. Email
needs a mail server:

```bash
HOMY_SMTP_URL=smtps://homy%40example.com:app-password@smtp.example.com:465
# or STARTTLS on 587:
# HOMY_SMTP_URL=smtp://user:password@smtp.example.com:587?tls=required
HOMY_SMTP_FROM="Homy <homy@example.com>"
```

Without `HOMY_SMTP_URL`, guests are kept and members are still invited in Homy, but nobody is
emailed. Answer links use `HOMY_PUBLIC_URL` when set, otherwise the address the event was saved
from. Events of Google and Microsoft calendars are left to those services, which email their
guests themselves.

The owner chooses the meeting links members can add in **Calendar → Calendar settings**:
- **Jitsi Meet**: on by default, with rooms on `meet.jit.si`; set your own Jitsi server there.
- **Google Meet**: members use their Google calendar account. Turn on the *Google Meet REST API*
  in your Google Cloud project; Homy asks for the `meetings.space.created` scope on sign-in, so
  accounts connected before need to sign in again.
- **Microsoft Teams**: work and school accounts only. Add the delegated permission
  `OnlineMeetings.ReadWrite` to the Entra app; members sign in again from the meeting menu.
- **Zoom**: create a *General app* (user-managed OAuth) in the Zoom Marketplace with the redirect
  URI `https://<your homy address>/api/calendar/oauth/callback` and the scopes
  `meeting:write:meeting` and `user:read:user`, then set `HOMY_ZOOM_CLIENT_ID` and
  `HOMY_ZOOM_CLIENT_SECRET`. Each member connects their own Zoom account.

Homy fetches the CalDAV and `.ics` addresses members give it. On a shared server, turn off
**Installation → Allow storages, mail and calendar servers on private networks** so those
addresses can't reach into the server's own network.

## Logs

The server keeps what happens in its database: problems, changes, background work and calls to other
services, each with its household, member, space and app. Read them in **Installation → Logs**; a
household's owner reads the household's in **Household → Logs**, without what happens in spaces they
don't see. Logs never hold what households keep in Homy, passwords or tokens.

- They stay **30 days** and take at most **1 GB**, oldest days first. Change both in Installation → Logs.
- Ordinary reads aren't kept. For a problem you can reproduce, turn on **Full detail** for up to 24 hours.
- Every answer of the API carries an `X-Trace-Id`: search for it to see everything that request caused.
- **Copy for an AI agent** copies what you see as text for Claude, ChatGPT or another agent.
- Claude, ChatGPT and Claude Code can also read them on their own: see [debugging.md](debugging.md).
- **Problems** groups errors that are the same. Installation admins hear about new ones in their linked
  chats and by email, at most once a day for each; mark one ignored to stop it.
- The app sends its own crashes too, and members can **report a problem** in their own words from their
  menu. The household's owner and installation admins read the reports, kept like problems for at least
  90 days.
- Backups leave logs out, not the reports. The server's console still shows its lines (`RUST_LOG`).

## Backups

### Single binary

```bash
homy-server backup /mnt/nas/homy-$(date +%F).tar.gz
```

The archive holds the database, every file under `HOMY_DATA_DIR` and the server key
(`secret.key`, without which saved passwords and keys can't be read). It works while the server
runs, and starts the database itself when the server is stopped. Run it nightly from cron or a
systemd timer, and keep copies off the server. Files kept in S3 or on connected storages are not in
the archive (the command says so); back those up with their own tools.

To restore, stop the server, then:

```bash
homy-server restore homy-2026-12-22.tar.gz            # into an empty installation
homy-server restore homy-2026-12-22.tar.gz --replace  # over the current data
```

The files it replaces are moved to `HOMY_DATA_DIR/backups/before-restore-<date>/`, never deleted.
A server refuses an archive made by a newer Homy: restore it with that version or a later one.

`homy-server check-backup <file>` reads a backup whole and says whether this server could restore it,
without changing anything. `homy-server backups <folder>` lists those in a folder, as JSON.

**Moving from Docker to the binary:** make an archive with `deploy/backup.sh`, then run
`homy-server restore <that archive>` with the binary. Restore reads both kinds of archive.
Copy the settings from your `.env` (the binary doesn't need `POSTGRES_PASSWORD` or `DATABASE_URL`).

### Docker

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
database, so back up the bucket with your provider's tools. The same goes for files that
households keep on their own connected storages.

## Upgrades

Single binary: stop the service, replace `homy-server` with the new version, start it again.
Docker:

```bash
cd homy && git pull
cd deploy && ./backup.sh && docker compose up -d --build
```

What Homy does on the first start of a new version:

1. It checks the database first. A database already updated by a newer Homy, or changed in a way
   this version doesn't know, is refused with a message, and nothing is touched.
2. If the update changes the database and it holds data, Homy first writes a backup to
   `HOMY_DATA_DIR/backups/pre-update-<date>-<from>-to-<to>.dump` (it checks the free space
   first). The last 5 are kept (`HOMY_UPDATE_BACKUPS`, `0` turns them off). With the built-in
   database, an update that can't be backed up doesn't start. With your own PostgreSQL, Homy
   warns and goes on when it can't (its `pg_dump` must be at least as new as your server).
3. Each database change is applied completely or not at all. If one fails, the server stops and
   names it; the database stays as it was before that change, and the backup's path is in the
   message.
4. Two servers never change the same database at once: the second waits.

**Installation** (admins) shows the running version, the database (built-in or your own) and
the last backup made before an update.

To go back to the previous version after an update changed the database, stop the server and
restore the pre-update backup with the previous version's binary (files are left as they are):

```bash
homy-server restore "$HOMY_DATA_DIR"/backups/pre-update-….dump --replace
```

Each release is tested against databases made by every earlier release.

## Configuration reference

| Variable | Default | |
| --- | --- | --- |
| `POSTGRES_PASSWORD` | (required with Docker) | Database password (compose builds `DATABASE_URL` from it). |
| `DATABASE_URL` | the built-in database | Your own PostgreSQL 17 with pgvector. Unset: Homy runs its own in `HOMY_DATA_DIR/postgres/` (release binaries). |
| `HOMY_UPDATE_BACKUPS` | `5` | How many database backups made before updates to keep in `HOMY_DATA_DIR/backups/`; `0` turns them off. |
| `HOMY_PG_BIN` | the bundled ones, then `PATH` | Folder with `pg_dump` and `pg_restore`, for backups of your own PostgreSQL. |
| `HOMY_PG_RUNTIME` | the bundled one | A Postgres folder (`bin/`, `lib/`, `share/`) to use as the built-in database (development). |
| `HOMY_PORT` | `8787` | Host port (compose). |
| `HOMY_BIND` | `0.0.0.0:8787` | Address and port to listen on (inside the container with Docker). |
| `HOMY_CONFIG` | the system's settings folder | Path of `homy.toml` (see [Options](#options)); empty: none. |
| `HOMY_NAME` | the computer's name | What the apps call this server. |
| `HOMY_DISCOVERY` | `on` | `off`: don't announce the server on the home network. |
| `HOMY_DATA_DIR` | `/data` | Local files and runtime data. Phone backups wait in `uploads/` while they arrive (deleted when taken, or after 24 hours). Document scans in progress keep their photos in `scans/` (deleted when saved, or 24 hours after their last change). Downloaded models are in `models/`. |
| `HOMY_WEB_DIR` | `/app/web` (Docker), built in (binary) | Built web app to serve instead of the one inside the binary. |
| `HOMY_ALLOWED_ORIGINS` | the app origins | Extra origins allowed to call the API (CORS). |
| `HOMY_ALLOW_SIGNUP` | `false` | Allow registration without an invite, until an admin sets it in **Installation**. |
| `HOMY_ADMIN_EMAILS` | none | Comma-separated emails made installation admins when they register or sign in. |
| `HOMY_PUBLIC_URL` | the request's origin | Where people reach Homy, until an admin sets it in **Installation → Remote access** (see [HTTPS and remote access](#https-and-remote-access)). |
| `HOMY_DOMAIN` | none | The domain the built-in Caddy gets a certificate for (`https` profile). |
| `HOMY_REMOTE_TUNNEL` | off | `on`: the built-in tunnel for the Homy apps, until an admin sets it. |
| `HOMY_IROH_RELAY` | n0's free relays | The tunnel's relay: `off` for none, or your `iroh-relay` address. |
| `HOMY_MAX_UPLOAD_MB` | `50` | Largest upload. |
| `HOMY_MAX_VIDEO_MB` | `1024` | Largest video added to Photos. |
| `HOMY_MAX_IMPORT_MB` | `20480` | Largest `.homy` archive a member imports (Settings → Your data). |
| `HOMY_AI_PROVIDER` | `claude` | The server default: `claude`, `openai`, `ollama` or `off` (households can choose their own). |
| `HOMY_AI_MODEL` | provider default | Model name. |
| `ANTHROPIC_API_KEY` | | Server-wide Claude key. |
| `OPENAI_API_KEY` | | Server-wide OpenAI key, for `HOMY_AI_PROVIDER=openai`. |
| `HOMY_OLLAMA_URL` | `http://localhost:11434` | Ollama address. |
| `HOMY_EMBED_MODEL` | `nomic-embed-text` | Embeddings model (Ollama). |
| `HOMY_MODEL_CATALOG` | built in | A JSON catalog of models to download in Installation → Models, replacing the built-in one. |
| `HOMY_LLAMA_SERVER` | downloaded | Path of your own llama.cpp `llama-server` to run language models with, for example one built for CUDA. |
| `HOMY_MODEL_AUTO_DOWNLOAD` | `on` | Download the models households use by default when the server starts. `off`: only what an admin downloads. |
| `HOMY_GOOGLE_CLIENT_ID`, `HOMY_GOOGLE_CLIENT_SECRET` | | OAuth app for Google Calendar accounts (see [Calendar accounts](#calendar-accounts)). |
| `HOMY_MICROSOFT_CLIENT_ID`, `HOMY_MICROSOFT_CLIENT_SECRET` | | OAuth app for Microsoft 365 / Outlook calendars. |
| `HOMY_SMTP_URL`, `HOMY_SMTP_FROM` | | Mail server and sender for calendar invitations (see [Invitations and meeting links](#invitations-and-meeting-links)). |
| `HOMY_ZOOM_CLIENT_ID`, `HOMY_ZOOM_CLIENT_SECRET` | | OAuth app for Zoom meeting links. |
| `HOMY_JOB_RETRY_SECS` | `30` | How long a failed background job waits before its first retry; each next retry waits twice as long, up to an hour. Failures, pauses and retries are on the Jobs page. |
| `HOMY_MIN_PASSWORD_LENGTH` | `10` | Shortest password an account may register with (at least 4). Leave it: only the development data (`pnpm dev:seed`) lowers it. |
| `HOMY_S3_BUCKET`, `HOMY_S3_REGION`, `HOMY_S3_ENDPOINT`, `HOMY_S3_ACCESS_KEY_ID`, `HOMY_S3_SECRET_ACCESS_KEY` | | Store files in S3-compatible storage. |
| `HOMY_SECRET_KEY` | generated into `$HOMY_DATA_DIR/secret.key` | 32 bytes, base64 or hex. Encrypts the credentials of connected storages and AI provider keys. |
| `HOMY_STORAGE_ROOTS` | none | Comma-separated folders on the server that admins may connect as storages. |
| `HOMY_TELEGRAM_API` | `https://api.telegram.org` | Telegram Bot API server. |
| `HOMY_WHATSAPP_API` | `https://graph.facebook.com/v21.0` | WhatsApp Graph API. |
| `HOMY_WA_BRIDGE_URL`, `HOMY_WA_BRIDGE_SECRET` | none | The WhatsApp bridge, for WhatsApp with a spare phone (see [WhatsApp](#whatsapp)). |
| `RUST_LOG` | `info` | Log level. |

## Troubleshooting

- **`docker compose logs -f homy`** or **`journalctl -u homy -f`** shows what the server is doing.
  The built-in database writes its own log to `HOMY_DATA_DIR/postgres/log/postgres.log`.
- **"another Homy server is already running"**: a server already uses this data folder. Stop
  it (`systemctl stop homy`) before starting another or restoring.
- **"can't run as root"**: run Homy as a regular user (the systemd unit uses `homy`).
- **"was updated by a newer Homy"**: you started an older version on newer data. Run the newer
  version, or restore the backup the message names.
- **"migration … failed"**: nothing was lost. Keep the message and the server log and report the
  problem. To run the previous version meanwhile, restore the pre-update backup the message
  names with it (see [Upgrades](#upgrades)).
- **The page loads but login fails from another device:** use the server's LAN address, not
  `localhost`.
- **Scans stay "Reading…":** check Settings → AI → Test. With Ollama, make sure both models are
  pulled.
- **Telegram bot doesn't answer:** check the logs for `telegram`. Only one Homy can poll a given
  bot token at a time.
