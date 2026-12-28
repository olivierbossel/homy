// `pnpm server`: the Homy API on the development data (database `homy_dev`, folder `data-dev/`),
// with fake mail, Telegram and WhatsApp services instead of the real ones. `pnpm dev:seed`
// rebuilds that data; see dev/README.md. (`pnpm server:plain` runs the API on .env as is.)
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import pg from "pg";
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
  SNAPSHOTS_DIR,
} from "../dev/seed/config.ts";
import { setAnchor } from "../dev/seed/lib/dates.ts";
import { createSnapshots } from "./dev-snapshots.mjs";
import { createDev, emptyState } from "./fakes/dev.mjs";
import { startHttp } from "./fakes/http.mjs";
import { startImap } from "./fakes/imap.mjs";
import { startSmtp } from "./fakes/smtp.mjs";
import { serverBinary } from "./server-binary.mjs";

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

/**
 * The API's process, which snapshots stop and start again. `on("exit")` only hears of an exit
 * nobody here asked for with `stop`.
 */
function apiProcess(run) {
  let child;
  let held = false; // stopped for a snapshot, or not started on one
  const listeners = [];
  const alive = () => child && child.exitCode === null && child.signalCode === null;
  const api = {
    start() {
      child = run();
      child.on("exit", (code) => {
        if (!held) for (const l of listeners) l(code);
      });
    },
    on: (_event, listener) => listeners.push(listener),
    kill(signal) {
      // Held and not running: nothing will exit, so say so.
      if (alive()) {
        held = false;
        child.kill(signal);
      } else for (const l of listeners) l(0);
    },
    async stop() {
      held = true;
      if (!alive()) return;
      const exited = new Promise((resolve) => child.once("exit", resolve));
      child.kill("SIGTERM");
      // It waits for open connections, which a browser keeps: don't wait with it.
      const force = setTimeout(() => child.kill("SIGKILL"), 2000);
      await exited;
      clearTimeout(force);
    },
    /** Starts it after a `stop`, and waits until it answers. */
    async restart() {
      api.start();
      const end = Date.now() + 5 * 60_000;
      for (;;) {
        // Still held: the fakes stay up, so another snapshot can be restored.
        if (!alive())
          throw new Error(
            "The API doesn't start on this data (from a newer version?): see the terminal",
          );
        const ok = await fetch(`${API_URL}/api/health`).then(
          (r) => r.ok,
          () => false,
        );
        if (ok) break;
        if (Date.now() > end) throw new Error("The API didn't start in 5 minutes");
        await new Promise((r) => setTimeout(r, 200));
      }
      held = false;
    },
  };
  return api;
}

/** The id of the household in the database, or null without one (or without the database). */
export async function householdId(url) {
  const db = new pg.Client({ connectionString: url.toString() });
  try {
    await db.connect();
    const { rows } = await db.query("SELECT id FROM households ORDER BY created_at LIMIT 1");
    return rows[0]?.id ?? null;
  } catch (e) {
    // No such database, or no such table: nothing was seeded. Anything else is a real problem.
    if (e.code === "3D000" || e.code === "42P01") return null;
    throw e;
  } finally {
    await db.end().catch(() => {});
  }
}

/**
 * Starts the fakes and the API; resolves with the API process. What `pnpm live` changes
 * (scripts/live-server.mjs): `extraEnv` for the API, the WhatsApp bridge's secret, and `telegram` (`startHttp`).
 */
export function startDevServer({
  quiet = false,
  extraEnv = {},
  bridgeSecret = BRIDGE_SECRET,
  telegram,
} = {}) {
  const env = loadEnv();
  const url = devDatabaseUrl(env);
  ensureDatabase(url);
  let binary = serverBinary();
  mkdirSync(join(DATA_DIR, "storages"), { recursive: true });

  // The fakes' state, filled by `load` and written by `save`. Restoring a snapshot loads it again,
  // so these objects stay the same and only their content changes.
  const bridge = { linked: new Set() };
  const smtp = { outbox: [] };
  const chats = emptyState();
  // Mail delivered while testing, after the dataset's own: its UIDs must not be given out again.
  const delivered = [];
  const save = () =>
    writeFileSync(
      FAKES_FILE,
      JSON.stringify(
        { bridgeLinked: [...bridge.linked], outbox: smtp.outbox, chats, delivered },
        null,
        1,
      ),
    );
  async function load() {
    // Data relative to "today" is relative to the seed day, so mail keeps its dates.
    if (existsSync(SEED_FILE)) setAnchor(new Date(JSON.parse(readFileSync(SEED_FILE, "utf8")).at));
    const saved = existsSync(FAKES_FILE) ? JSON.parse(readFileSync(FAKES_FILE, "utf8")) : {};
    bridge.linked.clear();
    for (const h of saved.bridgeLinked ?? []) bridge.linked.add(h);
    smtp.outbox.splice(0, Number.POSITIVE_INFINITY, ...(saved.outbox ?? []));
    Object.assign(chats, emptyState(), saved.chats);
    delivered.splice(0, Number.POSITIVE_INFINITY, ...(saved.delivered ?? []));
    // The mailboxes' content, from dev/seed/mail.ts (loaded lazily: it builds PDFs).
    const { mailboxes } = await import("../dev/seed/mail.ts");
    imap.mailboxes.clear();
    for (const [login, messages] of mailboxes())
      for (const m of messages) imap.deliver(login, m.raw, m.date);
    for (const m of delivered) imap.deliver(m.user, m.raw, m.date);
  }

  const imap = startImap({
    port: IMAP_PORT,
    password: MAIL_PASSWORD,
    refuse: (login) => dev.failing("mailbox", login),
  });
  startSmtp({
    port: SMTP_PORT,
    outbox: smtp.outbox,
    onMessage: save,
    refuse: (address) => dev.failing("mail", address),
  });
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
  const serverEnv = {
    ...apiEnv,
    HOMY_BIND: `127.0.0.1:${API_PORT}`,
    // An installed Homy's settings and name on the network aren't this server's.
    HOMY_CONFIG: "",
    HOMY_DISCOVERY: "off",
    HOMY_DATA_DIR: DATA_DIR,
    HOMY_ADMIN_EMAILS: "olivier.bossel@gmail.com",
    // The dev accounts' passwords are short (dev/seed/users.ts).
    HOMY_MIN_PASSWORD_LENGTH: "4",
    HOMY_STORAGE_ROOTS: join(DATA_DIR, "storages"),
    HOMY_TELEGRAM_API: `http://127.0.0.1:${FAKES_PORT}`,
    HOMY_WA_BRIDGE_URL: `http://127.0.0.1:${FAKES_PORT}/bridge`,
    HOMY_WA_BRIDGE_SECRET: bridgeSecret,
    // Every mail the server sends lands in the fake outbox (http://127.0.0.1:8781/mail):
    // the dev accounts' addresses are real, and must never get mail from here.
    HOMY_SMTP_URL: `smtp://127.0.0.1:${SMTP_PORT}`,
    HOMY_SMTP_FROM: "Homy dev <homy@dev.homy>",
    RUST_LOG: quiet ? "warn" : (env.RUST_LOG ?? "info,homy=debug"),
    ...extraEnv,
  };
  // After a snapshot, the server built at start runs again: no build, whatever is being edited.
  const api = apiProcess(() => spawn(binary, [], { cwd: ROOT, stdio: "inherit", env: serverEnv }));
  const pause = async () => {
    await api.stop();
  };
  const resume = async () => {
    await api.restart();
  };
  const snapshots = createSnapshots({
    url,
    dataDir: DATA_DIR,
    dir: SNAPSHOTS_DIR,
    api: {
      stop: pause,
      async start() {
        // Restoring replaced the folder this was in.
        writeFileSync(PID_FILE, String(process.pid));
        await resume();
      },
    },
    flush: save,
    reload: load,
  });
  const dev = createDev({
    env: apiEnv,
    apiUrl: API_URL,
    origins: apiEnv.HOMY_ALLOWED_ORIGINS.split(",").map((o) => o.trim()),
    bridgeSecret,
    mail: { smtp, deliver, password: MAIL_PASSWORD, imapPort: IMAP_PORT, smtpPort: SMTP_PORT },
    state: chats,
    snapshots,
    save,
  });
  startHttp({
    port: FAKES_PORT,
    imap: { ...imap, deliver },
    smtp,
    bridge,
    bridgeSecret,
    botUsername: "bossel_homy_bot",
    telegram,
    onChange: save,
    dev,
  });
  const mail = load();
  api.start();
  writeFileSync(PID_FILE, String(process.pid));
  api.on("exit", () => rmSync(PID_FILE, { force: true }));
  /** Runs the API from another build. */
  async function swap(next) {
    binary = next;
    await pause();
    await resume();
  }
  return { child: api, mail, snapshots, swap };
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
