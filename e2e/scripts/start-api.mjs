// Starts a Homy API for end-to-end tests on its own database (`homy_e2e`), created if missing.
// Reads DATABASE_URL from the repository's .env, like `pnpm server`.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createDev, emptyState } from "../../scripts/fakes/dev.mjs";
import { startHttp } from "../../scripts/fakes/http.mjs";
import { startImap } from "../../scripts/fakes/imap.mjs";
import { startSmtp } from "../../scripts/fakes/smtp.mjs";
import { serverBinary } from "../../scripts/server-binary.mjs";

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

// The fakes the API talks to instead of the real services (scripts/fakes, shared with `dev/`):
// a Telegram Bot API and WhatsApp bridge, an IMAP server (any user, password "app-pass") and an
// SMTP server. Tests drive them through the control endpoints of `scripts/fakes/http.mjs`.
const telegramPort = Number(process.env.E2E_TELEGRAM_PORT ?? "8791");
const BRIDGE_SECRET = "e2e-bridge-secret-0123456789";
const imapPort = Number(process.env.E2E_IMAP_PORT ?? "8792");
const imap = startImap({ port: imapPort });
const smtpPort = Number(process.env.E2E_SMTP_PORT ?? "8793");
const smtp = startSmtp({ port: smtpPort });
const apiPort = process.env.E2E_API_PORT ?? "8790";
const appUrl = process.env.E2E_APP_URL ?? "http://localhost:7420";
const dev = createDev({
  env: { DATABASE_URL: url.toString(), HOMY_AI_PROVIDER: "off" },
  apiUrl: `http://127.0.0.1:${apiPort}`,
  origins: [appUrl],
  bridgeSecret: BRIDGE_SECRET,
  mail: { smtp, deliver: imap.deliver, password: "app-pass", imapPort, smtpPort },
  state: emptyState(),
});
startHttp({ port: telegramPort, imap, smtp, bridgeSecret: BRIDGE_SECRET, dev });

// One server per data folder: a run next to another checkout's gives its own (`E2E_DATA_DIR`).
const dataDir = process.env.E2E_DATA_DIR ?? join(root, "e2e", ".data");
const storageRoot = join(dataDir, "storages");
mkdirSync(storageRoot, { recursive: true });

// Tiny models served from files, so Installation → Models downloads without the network. The one
// that takes a while comes from the fakes, on this run's port.
const fixtures = join(root, "e2e", "fixtures", "models");
const catalog = JSON.parse(readFileSync(join(fixtures, "catalog.json"), "utf8"));
for (const f of catalog.models.flatMap((m) => m.files))
  f.url = f.url.includes("://")
    ? f.url.replace("127.0.0.1:8791", `127.0.0.1:${telegramPort}`)
    : `file://${join(fixtures, f.url)}`;
const catalogFile = join(dataDir, "catalog.json");
writeFileSync(catalogFile, JSON.stringify(catalog));

const child = spawn(
  // Built once for every checkout with the same `server/`.
  process.env.E2E_SERVER ?? serverBinary(),
  [],
  {
    cwd: root,
    stdio: "inherit",
    env: {
      ...env,
      DATABASE_URL: url.toString(),
      HOMY_BIND: `127.0.0.1:${apiPort}`,
      // An installed Homy's settings and name on the network aren't this server's.
      HOMY_CONFIG: "",
      HOMY_DISCOVERY: "off",
      HOMY_DATA_DIR: dataDir,
      HOMY_ALLOWED_ORIGINS: appUrl,
      HOMY_ALLOW_SIGNUP: "true",
      // Failed jobs retry after 1 s, 2 s, 4 s… so failures show within a test.
      HOMY_JOB_RETRY_SECS: "1",
      HOMY_ADMIN_EMAILS: "admin@e2e.test",
      // Admins may connect folders under it as storages (storage.spec.ts).
      HOMY_STORAGE_ROOTS: storageRoot,
      HOMY_AI_PROVIDER: "off",
      HOMY_MODEL_CATALOG: catalogFile,
      HOMY_LLAMA_SERVER: join(root, "scripts", "fakes", "llama-server.mjs"),
      HOMY_TELEGRAM_API: `http://127.0.0.1:${telegramPort}`,
      HOMY_WA_BRIDGE_URL: `http://127.0.0.1:${telegramPort}/bridge`,
      HOMY_WA_BRIDGE_SECRET: BRIDGE_SECRET,
      HOMY_SMTP_URL: `smtp://127.0.0.1:${smtpPort}`,
      HOMY_SMTP_FROM: "Homy <homy@e2e.test>",
      RUST_LOG: "warn",
    },
  },
);
for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, () => child.kill(sig));
child.on("exit", (code) => process.exit(code ?? 0));
