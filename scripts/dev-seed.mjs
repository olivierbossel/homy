// `pnpm dev:seed`: rebuilds the development data from `dev/seed/` (git is the truth).
// Drops and recreates the `homy_dev` database and `data-dev/`, starts the dev server, replays the
// seed through the API, then keeps the server running (`--exit` stops it once seeded).
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createConnection } from "node:net";
import {
  API_PORT,
  API_URL,
  DATA_DIR,
  DATASET,
  DEV_DB,
  FAKES_PORT,
  IMAP_PORT,
  PID_FILE,
  SEED_FILE,
  SMTP_PORT,
} from "../dev/seed/config.ts";
import { devDatabaseUrl, householdId, loadEnv, psql, startDevServer } from "./dev-server.mjs";

const exitAfter = process.argv.includes("--exit");

const listening = (port) =>
  new Promise((resolve) => {
    const s = createConnection({ port, host: "127.0.0.1" });
    s.once("connect", () => {
      s.destroy();
      resolve(true);
    });
    s.once("error", () => resolve(false));
  });

// Guards: only ever `homy_dev`, only a server this script starts, on this machine.
const url = devDatabaseUrl(loadEnv());
if (url.pathname !== `/${DEV_DB}`) throw new Error(`refusing to seed ${url.pathname}`);
if (!["localhost", "127.0.0.1", "::1", "[::1]"].includes(url.hostname)) {
  console.error(`Refusing to seed a database on ${url.hostname}: dev data stays on this computer.`);
  process.exit(1);
}
// A dev server already running (`pnpm server`, or an earlier `dev:seed`) is stopped: the seed
// starts its own on the fresh database.
const running = existsSync(PID_FILE) ? Number(readFileSync(PID_FILE, "utf8")) : 0;
let command = "";
try {
  if (running) command = execFileSync("ps", ["-o", "command=", "-p", String(running)]).toString();
} catch {
  // Not running any more.
}
if (/dev-(server|seed)\.mjs/.test(command)) {
  console.log(`Stopping the running dev server (pid ${running})…`);
  process.kill(running, "SIGTERM");
  // Wait for the whole process to exit: it holds the fakes' ports until its API has stopped.
  const alive = () => {
    try {
      process.kill(running, 0);
      return true;
    } catch {
      return false;
    }
  };
  for (let i = 0; i < 60 && alive(); i++) await new Promise((r) => setTimeout(r, 500));
}

for (const [what, port] of [
  ["the dev API", API_PORT],
  ["the fakes", FAKES_PORT],
  ["the fake IMAP", IMAP_PORT],
  ["the fake SMTP", SMTP_PORT],
])
  if (await listening(port)) {
    console.error(
      `Port ${port} (${what}) is in use by a server that isn't the dev server (\`pnpm server:plain\`?): stop it first, ` +
        "or pick other ports with DEV_API_PORT, DEV_FAKES_PORT, DEV_IMAP_PORT, DEV_SMTP_PORT.",
    );
    process.exit(1);
  }

console.log(`Resetting ${DEV_DB} and ${DATA_DIR}…`);
try {
  psql(url, `DROP DATABASE IF EXISTS ${DEV_DB} WITH (FORCE)`);
} catch (e) {
  console.error("Could not reach Postgres. Is `docker compose up -d db` running?");
  throw e;
}
rmSync(DATA_DIR, { recursive: true, force: true });
mkdirSync(DATA_DIR, { recursive: true });
const seededAt = new Date();
writeFileSync(SEED_FILE, JSON.stringify({ at: seededAt.toISOString() }));

const { child, mail, snapshots } = startDevServer({ quiet: true });
let stopping = false;
const stop = (code) => {
  stopping = true;
  child.kill("SIGTERM");
  process.exitCode = code;
};
for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, () => stop(130));
child.on("exit", (code) => {
  if (!stopping) console.error(`The dev API stopped (${code}).`);
  process.exit(stopping ? process.exitCode : (code ?? 1));
});

console.log("Starting the dev API (the first build takes a few minutes)…");
const deadline = Date.now() + 15 * 60_000;
for (;;) {
  const ok = await fetch(`${API_URL}/api/health`)
    .then((r) => r.ok)
    .catch(() => false);
  if (ok) break;
  if (Date.now() > deadline) {
    console.error("The dev API didn't start in 15 minutes.");
    stop(1);
  }
  await new Promise((r) => setTimeout(r, 1000));
}
await mail;

try {
  const { seed } = await import(
    DATASET === "demo" ? "../dev/demo/index.ts" : "../dev/seed/index.ts"
  );
  await seed({ apiUrl: API_URL, seededAt });
  // Only now: a seed that was interrupted doesn't count (`pnpm live` checks).
  writeFileSync(
    SEED_FILE,
    JSON.stringify({ at: seededAt.toISOString(), household: await householdId(url) }),
  );
  // The app's Dev button goes back to it in seconds.
  await snapshots.save("seeded", { replace: true });
  console.log('\nSaved as the snapshot "seeded" (Dev → Snapshots in the app).');
} catch (e) {
  console.error("\nSeeding failed:", e instanceof Error ? e.message : e);
  stop(1);
}
if (!stopping) {
  if (exitAfter) stop(0);
  else
    console.log(
      `\nThe dev API keeps running on ${API_URL} (Ctrl-C to stop; \`pnpm server\` starts it again).`,
    );
}
