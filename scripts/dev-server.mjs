// `pnpm server`: the Homy API on the development data (database `homy_dev`, folder `data-dev/`),
// with fake mail, Telegram and WhatsApp services instead of the real ones. `pnpm dev:seed`
// rebuilds that data; see dev/README.md. (`pnpm server:plain` runs the API on .env as is.)
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import {
  API_PORT,
  API_URL,
  BRIDGE_SECRET,
  DATA_DIR,
  DEV_DB,
  FAKES_FILE,
  FAKES_PORT,
  IMAP_PORT,
  MAIL_PASSWORD,
  PID_FILE,
  ROOT,
  SEED_FILE,
  SMTP_PORT,
} from "../dev/seed/config.ts";
import { setAnchor } from "../dev/seed/lib/dates.ts";
import { createDev, emptyState } from "./fakes/dev.mjs";
import { startHttp } from "./fakes/http.mjs";
import { startImap } from "./fakes/imap.mjs";
import { startSmtp } from "./fakes/smtp.mjs";

/** The repository's .env, under what the shell already set. */
export function loadEnv() {
  const env = { ...process.env };
  const file = join(ROOT, ".env");
  if (existsSync(file))
    for (const line of readFileSync(file, "utf8").split("\n")) {
      const m = line.match(/^\s*([A-Z_][A-Z0-9_]*)\s*=\s*(.*)\s*$/);
      if (m && env[m[1]] === undefined) env[m[1]] = m[2].replace(/^["']|["']$/g, "");
    }
  return env;
}

/**
 * DATABASE_URL pointed at `homy_dev` (same server and credentials). Without a .env (a fresh clone,
 * a worktree), the compose Postgres of `.env.example`.
 */
export function devDatabaseUrl(env) {
  const url = new URL(env.DATABASE_URL ?? "postgres://homy:homy@localhost:5433/homy");
  url.pathname = `/${DEV_DB}`;
  return url;
}

/**
 * Runs SQL on the server's `postgres` database: in the Docker container that publishes the URL's
 * port (whichever checkout or worktree started it), else with a local `psql`.
 */
export function psql(url, sql) {
  const port = url.port || "5432";
  let container = "";
  try {
    container = execFileSync(
      "docker",
      ["ps", "--filter", `publish=${port}`, "--format", "{{.Names}}"],
      { stdio: ["ignore", "pipe", "ignore"] },
    )
      .toString()
      .trim()
      .split("\n")[0];
  } catch {
    // No Docker: a local psql.
  }
  const args = ["-U", url.username, "-d", "postgres", "-tAc", sql];
  const [cmd, argv, env] = container
    ? ["docker", ["exec", container, "psql", ...args], process.env]
    : [
        "psql",
        ["-h", url.hostname, "-p", port, ...args],
        { ...process.env, PGPASSWORD: decodeURIComponent(url.password) },
      ];
  return execFileSync(cmd, argv, { env, stdio: ["ignore", "pipe", "inherit"] })
    .toString()
    .trim();
}

export function ensureDatabase(url) {
  try {
    if (psql(url, `SELECT 1 FROM pg_database WHERE datname = '${DEV_DB}'`) !== "1")
      psql(url, `CREATE DATABASE ${DEV_DB}`);
  } catch (e) {
    console.error("Could not reach Postgres. Is `docker compose up -d db` running?");
    throw e;
  }
}

/** Starts the fakes and the API; resolves with the API process. */
export function startDevServer({ quiet = false } = {}) {
  const env = loadEnv();
  const url = devDatabaseUrl(env);
  ensureDatabase(url);
  mkdirSync(join(DATA_DIR, "storages"), { recursive: true });

  // Data relative to "today" is relative to the seed day, so mail keeps its dates.
  if (existsSync(SEED_FILE)) setAnchor(new Date(JSON.parse(readFileSync(SEED_FILE, "utf8")).at));
  const saved = existsSync(FAKES_FILE) ? JSON.parse(readFileSync(FAKES_FILE, "utf8")) : {};
  const bridge = { linked: new Set(saved.bridgeLinked ?? []) };
  const smtp = { outbox: saved.outbox ?? [] };
  const chats = { ...emptyState(), ...saved.chats };
  // Mail delivered while testing, after the dataset's own: its UIDs must not be given out again.
  const delivered = saved.delivered ?? [];
  const save = () =>
    writeFileSync(
      FAKES_FILE,
      JSON.stringify(
        { bridgeLinked: [...bridge.linked], outbox: smtp.outbox, chats, delivered },
        null,
        1,
      ),
    );

  const imap = startImap({ port: IMAP_PORT, password: MAIL_PASSWORD });
  startSmtp({ port: SMTP_PORT, outbox: smtp.outbox, onMessage: save });
  const deliver = (user, raw, date = new Date().toISOString()) => {
    delivered.push({ user, raw, date });
    save();
    return imap.deliver(user, raw, date);
  };
  const apiEnv = {
    ...env,
    DATABASE_URL: url.toString(),
    HOMY_ALLOWED_ORIGINS: env.HOMY_ALLOWED_ORIGINS ?? "http://localhost:7420",
  };
  startHttp({
    port: FAKES_PORT,
    imap: { ...imap, deliver },
    smtp,
    bridge,
    bridgeSecret: BRIDGE_SECRET,
    botUsername: "bossel_homy_bot",
    onChange: save,
    dev: createDev({
      env: apiEnv,
      apiUrl: API_URL,
      origins: apiEnv.HOMY_ALLOWED_ORIGINS.split(",").map((o) => o.trim()),
      bridgeSecret: BRIDGE_SECRET,
      mail: { smtp, deliver, password: MAIL_PASSWORD, imapPort: IMAP_PORT, smtpPort: SMTP_PORT },
      state: chats,
      save,
    }),
  });
  // The mailboxes' content, from dev/seed/mail.ts (loaded lazily: it builds PDFs).
  const mail = import("../dev/seed/mail.ts").then(({ mailboxes }) => {
    for (const [login, messages] of mailboxes())
      for (const m of messages) imap.deliver(login, m.raw, m.date);
    for (const m of [...delivered]) imap.deliver(m.user, m.raw, m.date);
  });

  const child = spawn(
    "cargo",
    ["run", "-q", "--manifest-path", join(ROOT, "server", "Cargo.toml"), "-p", "homy-api"],
    {
      cwd: ROOT,
      stdio: "inherit",
      env: {
        ...apiEnv,
        HOMY_BIND: `127.0.0.1:${API_PORT}`,
        HOMY_DATA_DIR: DATA_DIR,
        HOMY_ADMIN_EMAILS: "olivier.bossel@gmail.com",
        // The dev accounts' passwords are short (dev/seed/users.ts).
        HOMY_MIN_PASSWORD_LENGTH: "4",
        HOMY_STORAGE_ROOTS: join(DATA_DIR, "storages"),
        HOMY_TELEGRAM_API: `http://127.0.0.1:${FAKES_PORT}`,
        HOMY_WA_BRIDGE_URL: `http://127.0.0.1:${FAKES_PORT}/bridge`,
        HOMY_WA_BRIDGE_SECRET: BRIDGE_SECRET,
        // Every mail the server sends lands in the fake outbox (http://127.0.0.1:8781/mail):
        // the dev accounts' addresses are real, and must never get mail from here.
        HOMY_SMTP_URL: `smtp://127.0.0.1:${SMTP_PORT}`,
        HOMY_SMTP_FROM: "Homy dev <homy@dev.homy>",
        RUST_LOG: quiet ? "warn" : (env.RUST_LOG ?? "info,homy=debug"),
      },
    },
  );
  writeFileSync(PID_FILE, String(process.pid));
  child.on("exit", () => rmSync(PID_FILE, { force: true }));
  return { child, mail };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const { child } = startDevServer();
  console.log(
    `Dev API on http://127.0.0.1:${API_PORT} (database ${DEV_DB}, data ${DATA_DIR}).\n` +
      `Fake services: outbox http://127.0.0.1:${FAKES_PORT}/mail, IMAP :${IMAP_PORT}, SMTP :${SMTP_PORT}.`,
  );
  for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, () => child.kill(sig));
  child.on("exit", (code) => process.exit(code ?? 0));
}
