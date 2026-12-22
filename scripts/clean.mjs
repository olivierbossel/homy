// Disk hygiene (see CLAUDE.md): sizes of rebuildable outputs, and cleaning them.
//   node scripts/clean.mjs --check   sizes and free space, deletes nothing
//   node scripts/clean.mjs           incremental caches, stale test binaries, e2e output
//   node scripts/clean.mjs --all     the above, then `cargo clean` and the app builds
// Only rebuildable outputs are touched: never .env, uploaded data, the database or TODO.md.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, rmSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const mode = process.argv.includes("--all")
  ? "all"
  : process.argv.includes("--check")
    ? "check"
    : "clean";

const OUTPUTS = [
  "server/target",
  "apps/homy/dist",
  "apps/homy/src-tauri/target",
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

const before = freeSpace();
if (mode === "check") {
  report();
  process.exit(0);
}

for (const profile of ["debug", "release"]) {
  remove(join(root, "server/target", profile, "incremental"));
  staleBinaries(join(root, "server/target", profile, "deps"));
}
for (const p of ["e2e/test-results", "e2e/playwright-report", "node_modules/.vite"]) {
  remove(join(root, p));
}
if (mode === "all") {
  execFileSync("cargo", ["clean", "--manifest-path", join(root, "server/Cargo.toml")], {
    stdio: "inherit",
  });
  for (const p of [
    "apps/homy/dist",
    "apps/homy/src-tauri/target",
    "apps/homy/node_modules/.vite",
  ]) {
    remove(join(root, p));
  }
}
report();
console.log(`freed ${human(Math.max(0, freeSpace() - before))}`);
