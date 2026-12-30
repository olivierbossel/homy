// `forklift demo`: the app and its API on the development data, for a person to try the work of this
// worktree at one address. Its ports, database (`homy_dev_lane_…`) and data (`data-dev/` of the
// worktree) are its own: `pnpm server` and the other worktrees never meet it. The first start seeds
// the data, the next ones keep it. `--clean` removes the database and the folders.
import { spawn } from "node:child_process";
import { existsSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";

const { FORKLIFT_LANE: lane, FORKLIFT_PORT: port } = process.env;
if (!/^lane-\d+$/.test(lane ?? "") || !port) {
  console.error("Start it with `forklift demo`, in the worktree of a task.");
  process.exit(1);
}
const at = (n) => String(Number(port) + n);
process.env.HOMY_DEV_DATASET = "dev";
process.env.HOMY_DEV_DB = `homy_dev_${lane.replace("-", "_")}`;
process.env.DEV_API_PORT = at(1);
process.env.DEV_FAKES_PORT = at(2);
process.env.DEV_IMAP_PORT = at(3);
process.env.DEV_SMTP_PORT = at(4);
process.env.HOMY_ALLOWED_ORIGINS = `http://localhost:${port}`;

const { API_URL, DATA_DIR, DEV_DB, FAKES_URL, ROOT, SEED_FILE, SNAPSHOTS_DIR } = await import(
  "../dev/seed/config.ts"
);
const { devDatabaseUrl, loadEnv, psql } = await import("./dev-server.mjs");

if (process.argv.includes("--clean")) {
  const url = devDatabaseUrl(loadEnv());
  // Its own, and those of its snapshots (scripts/dev-snapshots.mjs).
  const mine = `datname = '${DEV_DB}' OR starts_with(datname, '${DEV_DB}_snap_')`;
  for (const db of psql(url, `SELECT datname FROM pg_database WHERE ${mine}`).split("\n"))
    if (db) psql(url, `DROP DATABASE IF EXISTS "${db}" WITH (FORCE)`);
  for (const dir of [DATA_DIR, SNAPSHOTS_DIR]) rmSync(dir, { recursive: true, force: true });
  console.log(`Removed ${DEV_DB} and its files.`);
  process.exit(0);
}

const children = [];
let stopping = false;
/** One that ends takes the others with it. */
const stop = (code) => {
  if (!stopping) process.exitCode = code;
  stopping = true;
  for (const c of children) c.kill("SIGTERM");
};
for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, () => stop(0));
const start = (cmd, args, options) => {
  const child = spawn(cmd, args, { cwd: ROOT, stdio: "inherit", ...options });
  child.on("error", (e) => {
    console.error(e.message);
    stop(1);
  });
  child.on("exit", (code) => stop(code ?? 1));
  children.push(child);
};

/** The seed writes the household last: one that was interrupted starts again. */
const seeded = () =>
  existsSync(SEED_FILE) && !!JSON.parse(readFileSync(SEED_FILE, "utf8")).household;
const answers = () =>
  fetch(`${API_URL}/api/health`).then(
    (r) => r.ok,
    () => false,
  );

start(process.execPath, [join("scripts", seeded() ? "dev-server.mjs" : "dev-seed.mjs")]);
while (!stopping && !(seeded() && (await answers()))) await new Promise((r) => setTimeout(r, 300));
// The app last: once its address answers, there is something to see.
if (!stopping)
  start("pnpm", ["exec", "vite", "--port", port, "--strictPort"], {
    cwd: join(ROOT, "apps", "homy"),
    env: { ...process.env, VITE_HOMY_SERVER: API_URL, VITE_HOMY_DEV_FAKES: FAKES_URL },
  });
