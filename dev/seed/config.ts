// Where the development server, its data and its fakes live. Kept apart from the default
// `pnpm server` data (`homy`, `data/`) and from e2e (`homy_e2e`, `e2e/.data`, ports 879x).
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
/**
 * Which data: `dev` (dev/seed, the development household) or `demo` (dev/demo, the invented family of
 * the website's screenshots), or `live` (dev/seed again, for `pnpm live`). Each has a database, a folder
 * and ports of its own.
 */
export const DATASET = process.env.HOMY_DEV_DATASET ?? "dev";
if (DATASET !== "dev" && DATASET !== "demo" && DATASET !== "live")
  throw new Error(`HOMY_DEV_DATASET is "dev", "demo" or "live", not ${DATASET}`);
const FOLDER = DATASET === "dev" ? "data-dev" : `data-dev-${DATASET}`;
const PORTS = { dev: 0, demo: 100, live: -10 }[DATASET];
/** The only database the dev scripts ever touch. A second checkout can name its own (`homy_dev_…`). */
export const DEV_DB =
  process.env.HOMY_DEV_DB ?? (DATASET === "dev" ? "homy_dev" : `homy_dev_${DATASET}`);
if (!/^homy_dev(_[a-z0-9_]+)?$/.test(DEV_DB))
  throw new Error(`HOMY_DEV_DB must start with "homy_dev", not be ${DEV_DB}`);
export const DATA_DIR = join(ROOT, FOLDER);
/** Snapshots saved from the app's Dev button (scripts/dev-snapshots.mjs). */
export const SNAPSHOTS_DIR = join(ROOT, `${FOLDER}-snapshots`);
/** The seed day, so data relative to "today" stays put after a restart; and once done, the household. */
export const SEED_FILE = join(DATA_DIR, "seed.json");
/** The running dev server's process, so `pnpm dev:seed` can stop it before rebuilding. */
export const PID_FILE = join(DATA_DIR, "server.pid");
/** What the fakes must remember across restarts (the linked WhatsApp, the outbox). */
export const FAKES_FILE = join(DATA_DIR, "fakes.json");

const port = (name: string, fallback: number) => Number(process.env[name] ?? fallback + PORTS);
export const API_PORT = port("DEV_API_PORT", 8787);
export const FAKES_PORT = port("DEV_FAKES_PORT", 8781);
export const IMAP_PORT = port("DEV_IMAP_PORT", 8782);
export const SMTP_PORT = port("DEV_SMTP_PORT", 8783);

export const API_URL = `http://127.0.0.1:${API_PORT}`;
export const FAKES_URL = `http://127.0.0.1:${FAKES_PORT}`;
/** The fake IMAP server's password for every mailbox. */
export const MAIL_PASSWORD = "app-pass";
/** The household's simulated bot (seed/core/channels.ts). */
export const BOT_TOKEN = "7000000001:DEV-bossel-homy-bot-token-xx";
export const BRIDGE_SECRET = "dev-bridge-secret-0123456789abcdef";
