// `pnpm e2e:full`: every end-to-end test and every server test on `main` as it is now, in a checkout of its own and at low
// priority, so that work goes on meanwhile. Start it in the background after a merge.
// It runs on this computer, and does nothing when the code is the one of the last full run.
//   pnpm e2e:full --due     also nothing when the last full run passed less than a day ago
//   pnpm e2e:full --force   whatever the last run was
//   pnpm e2e:full --status  the last run, and what failed
import { execFileSync, spawn } from "node:child_process";
import {
  closeSync,
  existsSync,
  mkdirSync,
  openSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { constants, setPriority } from "node:os";
import { join } from "node:path";
import { codeKey } from "./e2e-related.mjs";
import { fullRunDue } from "./runs.mjs";
import { mainCheckout } from "./server-binary.mjs";

const main = mainCheckout();
const dir = join(main, "node_modules", ".cache", "homy-e2e");
const [LAST, LOCK, LOG] = ["last.json", "running.pid", "full.log"].map((f) => join(dir, f));
const checkout = join(main, ".claude", "worktrees", "e2e-full");
const git = (...a) =>
  execFileSync("git", a, { cwd: main, stdio: ["ignore", "pipe", "inherit"] })
    .toString()
    .trim();

const last = existsSync(LAST) ? JSON.parse(readFileSync(LAST, "utf8")) : null;
const describe = (r) =>
  [
    `Full run of ${r.commit.slice(0, 7)}, ${r.at}, ${r.minutes} min: ${r.passed ? "passed" : "FAILED"}`,
    ...r.failed.map((f) => `  ${f}`),
    ...(r.passed ? [] : [`  Log: ${LOG}`]),
  ].join("\n");

function running() {
  if (!existsSync(LOCK)) return false;
  try {
    process.kill(Number(readFileSync(LOCK, "utf8")), 0);
    return true;
  } catch {
    return false;
  }
}

const removeCheckout = () => {
  if (existsSync(checkout)) git("worktree", "remove", "--force", checkout);
};

async function run() {
  const commit = git("rev-parse", "main");
  const force = process.argv.includes("--force");
  if (!force && last?.commit === commit)
    return console.log(`Nothing new on main.\n${describe(last)}`);
  if (!force && process.argv.includes("--due") && !fullRunDue(last, commit))
    return console.log(`Not due yet: nothing was run.\n${describe(last)}`);
  mkdirSync(dir, { recursive: true });
  if (running()) return console.log("A full run is under way already.");
  rmSync(LOCK, { force: true });
  try {
    writeFileSync(LOCK, String(process.pid), { flag: "wx" });
  } catch {
    return console.log("A full run is under way already.");
  }
  setPriority(constants.priority.PRIORITY_LOW); // and so do the processes it starts
  const log = openSync(LOG, "w");
  let child;
  let stopped = false;
  const sh = (args) =>
    new Promise((resolve) => {
      if (stopped) return resolve(1);
      child = spawn("pnpm", args, {
        cwd: checkout,
        stdio: ["ignore", log, log],
        // In the queue of builds and test runs, after every session at work (heavy.mjs).
        env: { E2E_WORKERS: "2", ...process.env, HOMY_HEAVY_LAST: "1" },
      });
      child.on("error", () => resolve(1));
      child.on("exit", (code) => resolve(code ?? 1));
    });
  for (const sig of ["SIGINT", "SIGTERM"])
    process.on(sig, () => {
      stopped = true;
      child?.kill(sig);
    });
  const start = Date.now();
  try {
    removeCheckout(); // left by a run that was killed
    git("worktree", "add", "--detach", checkout, commit);
    const key = codeKey(checkout);
    if (!force && last?.key === key) {
      writeFileSync(LAST, JSON.stringify({ ...last, commit }, null, 1));
      return console.log(`Only documents changed on main.\n${describe(last)}`);
    }
    const all = ["--all", ...(force ? ["--force"] : [])];
    let status = await sh(["install", "--frozen-lockfile", "--prefer-offline"]);
    if (status === 0) {
      const server = await sh(["server:related", ...all]);
      status = (await sh(["e2e:related", ...all])) || server;
    }
    if (stopped) return console.log("Stopped.");
    const failed = [
      ...readFileSync(LOG, "utf8").matchAll(
        /^(?: {4}(?=\[(?:desktop|mobile|admin)\] › )|(?=test \S+ .*\.\.\. FAILED$))(.+)$/gm,
      ),
    ];
    const result = {
      commit,
      key,
      at: new Date().toISOString(),
      minutes: Math.round((Date.now() - start) / 60_000),
      passed: status === 0,
      failed: [...new Set(failed.map((m) => m[1].replace(/ ─+$/, "").trim()))],
    };
    writeFileSync(LAST, JSON.stringify(result, null, 1));
    console.log(describe(result));
    process.exitCode = status;
  } finally {
    closeSync(log);
    removeCheckout();
    rmSync(LOCK, { force: true });
  }
}

if (process.argv.includes("--status"))
  console.log(
    [running() ? "A full run is under way." : "", last ? describe(last) : "No full run yet."]
      .filter(Boolean)
      .join("\n"),
  );
else await run();
