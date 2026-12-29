// Disk hygiene (see CLAUDE.md): sizes of rebuildable outputs, and cleaning them.
//   node scripts/clean.mjs --check   sizes and free space, deletes nothing
//   node scripts/clean.mjs           old incremental caches, stale test binaries, e2e output
//   node scripts/clean.mjs --all     the above, then `cargo clean` and the app builds
//   node scripts/clean.mjs --auto    before builds: when less than 20 GB is free, the default
//                                    clean in this checkout and every other one (main and
//                                    .claude/worktrees/*), skipping a target cargo is building
//                                    and the output of browser tests that run, and all the
//                                    incremental caches with it
// Only rebuildable outputs are touched: never .env, uploaded data, the database or TODO.md.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, rmSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { staleIncremental, staleUnits, worksIn } from "./stale-builds.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const mode = process.argv.includes("--all")
  ? "all"
  : process.argv.includes("--check")
    ? "check"
    : process.argv.includes("--auto")
      ? "auto"
      : "clean";
/** Below this (`HOMY_CLEAN_BELOW_GB`, default 20), `--auto` cleans; `--all` is then worth a look. */
const LOW = Number(process.env.HOMY_CLEAN_BELOW_GB ?? 20) * 1024 ** 3;

const OUTPUTS = [
  "server/target",
  "apps/homy/dist",
  "apps/homy/dist-maps",
  "apps/homy/src-tauri/target",
  "apps/server/dist",
  "apps/server/src-tauri/target",
  "node_modules/.vite",
  "apps/homy/node_modules/.vite",
  "e2e/test-results",
  "e2e/playwright-report",
  "e2e/.data",
  ".impeccable/review",
];

function size(path) {
  if (!existsSync(path)) return 0;
  try {
    return Number(execFileSync("du", ["-sk", path]).toString().split("\t")[0]) * 1024;
  } catch {
    return 0;
  }
}

function human(bytes) {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  while (bytes >= 1024 && i < units.length - 1) {
    bytes /= 1024;
    i++;
  }
  return `${bytes.toFixed(i > 1 ? 1 : 0)} ${units[i]}`;
}

function freeSpace() {
  const out = execFileSync("df", ["-k", root]).toString().trim().split("\n").pop();
  return Number(out.split(/\s+/)[3]) * 1024;
}

function report() {
  for (const p of OUTPUTS) {
    const s = size(join(root, p));
    if (s > 0) console.log(`${human(s).padStart(9)}  ${p}`);
  }
  console.log(`${human(freeSpace()).padStart(9)}  free on disk`);
}

function remove(path) {
  if (existsSync(path)) rmSync(path, { recursive: true, force: true });
}

/** Keep only the newest build of each test/bin executable in target/<profile>/deps. */
function staleBinaries(deps) {
  if (!existsSync(deps)) return;
  const newest = new Map();
  const all = [];
  for (const f of readdirSync(deps)) {
    const m = f.match(/^(.+)-([0-9a-f]{16})$/);
    if (!m) continue;
    const st = statSync(join(deps, f));
    if (!st.isFile()) continue;
    all.push({ f, name: m[1], time: st.mtimeMs });
    const best = newest.get(m[1]);
    if (!best || st.mtimeMs > best.time) newest.set(m[1], { f, time: st.mtimeMs });
  }
  for (const b of all) {
    if (newest.get(b.name).f === b.f) continue;
    for (const ext of ["", ".d"]) remove(join(deps, b.f + ext));
    remove(join(deps, `${b.f}.dSYM`));
  }
}

/** Every checkout of this repository: the main one and its worktrees. */
function checkouts() {
  try {
    const common = execFileSync(
      "git",
      ["rev-parse", "--path-format=absolute", "--git-common-dir"],
      {
        cwd: root,
      },
    )
      .toString()
      .trim();
    const out = execFileSync("git", ["worktree", "list", "--porcelain"], { cwd: root }).toString();
    const all = out
      .split("\n")
      .filter((l) => l.startsWith("worktree "))
      .map((l) => l.slice("worktree ".length))
      .filter((p) => existsSync(p));
    return all.length > 0 ? all : [dirname(common)];
  } catch {
    return [root];
  }
}

/** Whether cargo is building in this target right now (it keeps its lock file open). */
function building(target) {
  for (const profile of ["debug", "release"]) {
    for (const name of [".cargo-lock", ".cargo-build-lock"]) {
      const lock = join(target, profile, name);
      if (!existsSync(lock)) continue;
      try {
        if (execFileSync("lsof", ["-t", lock]).toString().trim()) return true;
      } catch {
        // lsof exits 1 when no process has it open.
      }
    }
  }
  return false;
}

/** Whether browser tests run in this checkout now: Playwright writes in their output until the end. */
function testing(dir) {
  try {
    const out = execFileSync("lsof", ["-a", "-d", "cwd", "-c", "node", "-Fn"], {
      stdio: ["ignore", "pipe", "ignore"],
    });
    return worksIn(out.toString(), join(dir, "e2e"));
  } catch {
    return false; // lsof exits 1 when it finds no process.
  }
}

/** The default clean of one checkout. */
function cleanCheckout(dir) {
  const target = join(dir, "server/target");
  if (!building(target)) {
    for (const profile of ["debug", "release"]) {
      // Those in use stay: without them the next change to homy-core compiles all of it again.
      const incremental = join(target, profile, "incremental");
      if (mode === "auto") remove(incremental);
      else for (const old of staleIncremental(incremental)) remove(old);
      staleBinaries(join(target, profile, "deps"));
      for (const unit of staleUnits(join(target, profile, "build"))) remove(unit);
    }
  }
  if (testing(dir)) return;
  for (const p of ["e2e/test-results", "e2e/playwright-report", "node_modules/.vite"]) {
    remove(join(dir, p));
  }
}

const before = freeSpace();
if (mode === "check") {
  report();
  process.exit(0);
}
if (mode === "auto") {
  if (before >= LOW) process.exit(0);
  console.log(`only ${human(before)} free: cleaning build caches in every checkout`);
  for (const dir of checkouts()) cleanCheckout(dir);
  const after = freeSpace();
  console.log(`freed ${human(Math.max(0, after - before))}, ${human(after)} free`);
  if (after < LOW) {
    console.log("still low: run `pnpm clean:all` in checkouts not in use, remove merged worktrees");
  }
  process.exit(0);
}

cleanCheckout(root);
if (mode === "all") {
  execFileSync("cargo", ["clean", "--manifest-path", join(root, "server/Cargo.toml")], {
    stdio: "inherit",
  });
  for (const p of [
    "apps/homy/dist",
    "apps/homy/dist-maps",
    "apps/homy/src-tauri/target",
    "apps/server/dist",
    "apps/server/src-tauri/target",
    "apps/homy/node_modules/.vite",
  ]) {
    remove(join(root, p));
  }
}
report();
console.log(`freed ${human(Math.max(0, freeSpace() - before))}`);
