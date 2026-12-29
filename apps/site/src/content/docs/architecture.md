Homy is one server, one app, and a database. The server holds all the rules. The app, the chats and the agents are different ways to reach the same services.

```text
 Browser, desktop, phone     Telegram, WhatsApp     Claude, ChatGPT…     Calendar and contact apps
            │ /api                    │ channels            │ /mcp                  │ /dav
            └─────────────────────────┴──────────┬──────────┴───────────────────────┘
                                          homy-server (Rust)
                              services · background jobs · local models
                                    │                        │
                          PostgreSQL + pgvector      files: disk, S3, NAS
```

## The repository

| Folder | What is in it |
| --- | --- |
| `server/` | The server: a Rust workspace with Axum and sqlx |
| `apps/homy/` | The app: React 19 and Tailwind v4, packaged with Tauri 2 for desktop and phones |
| `apps/site/` | This website, with Astro |
| `packages/core/` | What the app knows without a screen: data hooks, validation, texts, dates and amounts |
| `packages/api-client/` | The TypeScript client, generated from the server |
| `integrations/` | The WhatsApp bridge and the OpenClaw skill |
| `openspec/` | One spec for each capability, and every past change |
| `e2e/` | Browser tests against a real server |
| `dev/` | Example data and fake services |

## The server

| Crate | Role |
| --- | --- |
| `homy-api` | HTTP: routes, sign-in, the OpenAPI document, MCP and DAV |
| `homy-core` | The services: every rule about households, spaces and apps |
| `homy-db` | Migrations and database access |
| `homy-jobs` | Background work, in a queue kept in Postgres |
| `homy-storage` | Files on disk, S3, SMB, SFTP or WebDAV |
| `homy-ai` | Providers such as Claude, OpenAI and Ollama, behind one interface |
| `homy-models` | Models that run on the server: faces, text in scans, search, voice, language |
| `homy-tunnel` | The built-in tunnel for the Homy apps |
| `homy-logs` | What happened, for admins and agents |

Routes stay thin. A route checks the request, calls a service in `homy-core` and returns its answer. The assistant's tools call the same services, so a rule written once holds everywhere.

## The core and the apps

The core is always there: accounts, households, spaces, Today, Inbox, files, AI, the assistant, chat channels and settings. On top of it are the apps a household turns on or off: Money, Documents, Calendar, Contacts, Shopping, Todo, Photos and Chores.

An app never depends on another being on. A bill shows in the calendar only when both apps are on. When an app is off, its routes answer 404, and its tools, its Today card and the links to it disappear. Its data stays, and comes back with it.

[Add an app](/docs/new-app/) shows where each part goes.

## Who sees what

Two filters protect every query:

1. **The household**, from the session or token, never from the request.
2. **The spaces** the member can see: their own, Family, and the shared ones they belong to.

What a member can't see answers 404. The assistant, chats, MCP, search and digests go through the same filters.

## Work in the background

Reading a document, analysing a photo or syncing a calendar can take a while, so these are jobs. The queue is a Postgres table, and jobs survive a restart. Members see them on the Jobs page, where a failed one can be tried again.

## The database

Homy uses PostgreSQL 17 with pgvector. The single program brings its own and keeps it private, without a network port. With Docker, it runs in a container next to Homy. Changes to the database are applied at startup, after a backup.

## AI, when there is some

Each task (reading a bill, searching documents, recognising faces, the assistant…) can run without AI, with a model on the server, or with an online service. The code asks for a capability, not for a provider. Every feature also has to work, in a simpler way, with AI off.
