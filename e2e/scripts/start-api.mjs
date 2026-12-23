// Starts a Homy API for end-to-end tests on its own database (`homy_e2e`), created if missing.
// Reads DATABASE_URL from the repository's .env, like `pnpm server`.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const env = { ...process.env };
const envFile = join(root, ".env");
if (existsSync(envFile)) {
  for (const line of readFileSync(envFile, "utf8").split("\n")) {
    const m = line.match(/^\s*([A-Z_][A-Z0-9_]*)\s*=\s*(.*)\s*$/);
    if (m && env[m[1]] === undefined) env[m[1]] = m[2].replace(/^["']|["']$/g, "");
  }
}
if (!env.DATABASE_URL && !process.env.E2E_DATABASE_URL)
  throw new Error("DATABASE_URL is not set (see .env.example)");
// CI passes its own database; locally we create `homy_e2e` in the compose Postgres.
const own = process.env.E2E_DATABASE_URL;
const url = new URL(own ?? env.DATABASE_URL);
const db = "homy_e2e";
if (!own) url.pathname = `/${db}`;

if (!own)
  try {
    execFileSync(
      "docker",
      [
        "compose",
        "exec",
        "-T",
        "db",
        "psql",
        "-U",
        url.username,
        "-d",
        "postgres",
        "-tc",
        `SELECT 1 FROM pg_database WHERE datname = '${db}'`,
      ],
      { cwd: root, stdio: ["ignore", "pipe", "inherit"] },
    )
      .toString()
      .trim() === "1" ||
      execFileSync(
        "docker",
        [
          "compose",
          "exec",
          "-T",
          "db",
          "psql",
          "-U",
          url.username,
          "-d",
          "postgres",
          "-c",
          `CREATE DATABASE ${db}`,
        ],
        { cwd: root, stdio: "inherit" },
      );
  } catch (e) {
    console.error("Could not create the e2e database. Is `docker compose up -d db` running?");
    throw e;
  }

// A fake Telegram Bot API, so tests can link chats and read what the bot sends:
// POST /e2e/updates {token, update} queues an update; GET /e2e/sent?chat_id= lists messages.
// Tokens containing "bad" are refused, like a wrong token.
const telegramPort = Number(process.env.E2E_TELEGRAM_PORT ?? "8791");
const queued = new Map(); // token -> updates
const sent = [];
const readJson = (req) =>
  new Promise((resolve) => {
    let body = "";
    req.on("data", (c) => {
      body += c;
    });
    req.on("end", () => resolve(body ? JSON.parse(body) : {}));
  });
createServer(async (req, res) => {
  const reply = (status, value) => {
    res.writeHead(status, { "content-type": "application/json" });
    res.end(JSON.stringify(value));
  };
  const url = new URL(req.url ?? "/", "http://fake");
  if (url.pathname === "/e2e/updates") {
    const { token, update } = await readJson(req);
    queued.set(token, [...(queued.get(token) ?? []), update]);
    return reply(200, { ok: true });
  }
  if (url.pathname === "/e2e/sent") {
    const chat = url.searchParams.get("chat_id");
    return reply(
      200,
      sent.filter((m) => !chat || String(m.chat_id) === chat),
    );
  }
  const m = url.pathname.match(/^\/bot([^/]+)\/(\w+)$/);
  if (!m) return reply(404, { ok: false, description: "Not Found" });
  const [, token, method] = m;
  const body = await readJson(req);
  if (token.includes("bad")) return reply(401, { ok: false, description: "Unauthorized" });
  switch (method) {
    case "getMe":
      return reply(200, { ok: true, result: { id: 1, is_bot: true, username: "homy_e2e_bot" } });
    case "getUpdates": {
      // Answer within a second, so new updates come through quickly.
      for (let i = 0; i < 10; i++) {
        const ready = (queued.get(token) ?? []).filter((u) => u.update_id >= (body.offset ?? 0));
        if (ready.length) {
          queued.set(token, []);
          return reply(200, { ok: true, result: ready });
        }
        await new Promise((r) => setTimeout(r, 100));
      }
      return reply(200, { ok: true, result: [] });
    }
    case "sendMessage":
      sent.push({ token, chat_id: body.chat_id, text: body.text });
      return reply(200, { ok: true, result: { message_id: sent.length } });
    default:
      return reply(200, { ok: true, result: true });
  }
}).listen(telegramPort, "127.0.0.1");

const storageRoot = join(root, "e2e", ".data", "storages");
mkdirSync(storageRoot, { recursive: true });

const child = spawn(
  "cargo",
  ["run", "-q", "--manifest-path", join(root, "server", "Cargo.toml"), "-p", "homy-api"],
  {
    cwd: root,
    stdio: "inherit",
    env: {
      ...env,
      DATABASE_URL: url.toString(),
      HOMY_BIND: `127.0.0.1:${process.env.E2E_API_PORT ?? "8790"}`,
      HOMY_DATA_DIR: join(root, "e2e", ".data"),
      HOMY_ALLOWED_ORIGINS: process.env.E2E_APP_URL ?? "http://localhost:7420",
      HOMY_ALLOW_SIGNUP: "true",
      // Failed jobs retry after 1 s, 2 s, 4 s… so failures show within a test.
      HOMY_JOB_RETRY_SECS: "1",
      HOMY_ADMIN_EMAILS: "admin@e2e.test",
      // Admins may connect folders under it as storages (storage.spec.ts).
      HOMY_STORAGE_ROOTS: storageRoot,
      HOMY_AI_PROVIDER: "off",
      // Tiny models served from files, so Installation → Models downloads without the network.
      HOMY_MODEL_CATALOG: join(root, "e2e", "fixtures", "models", "catalog.json"),
      HOMY_TELEGRAM_API: `http://127.0.0.1:${telegramPort}`,
      RUST_LOG: "warn",
    },
  },
);
for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, () => child.kill(sig));
child.on("exit", (code) => process.exit(code ?? 0));
