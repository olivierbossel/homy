// `pnpm server:related`: the server tests of what this branch changes, compared with `main`: the
// unit tests of the crates it touches and the areas of the integration tests (`tests/it`) about them.
//   pnpm server:related --list          what would run, and why
//   pnpm server:related                 run it
//   pnpm server:related photos inbox    these areas instead (part of their name)
//   pnpm server:related --force         also what passed and that no change since is about
//   pnpm server:related --all           everything (the daily run of `pnpm e2e:full` does it on main)
// A change it can't place (what every crate uses, Cargo.lock) runs everything.
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { about, changedFiles, VAGUE, words } from "./e2e-related.mjs";
import { heavy } from "./heavy.mjs";
import { passedTests } from "./passed-tests.mjs";
import { filesNow, keyOf } from "./server-binary.mjs";
import { seedTarget } from "./server-target.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const CRATES = "ai api core db jobs logs models storage tunnel".split(" ").map((c) => `homy-${c}`);

/** Every area of the integration tests. */
export const areas = (root = ROOT) =>
  [
    ...readFileSync(join(root, "server/crates/homy-api/tests/it/main.rs"), "utf8").matchAll(
      /^mod (\w+);/gm,
    ),
  ]
    .map((m) => m[1])
    .filter((m) => m !== "common");

const known = (name) => words(name.replaceAll("_", "-")).filter((w) => !VAGUE.has(w));

/** The areas and crates whose tests name a file. */
function usersOf(text) {
  const names = (f) => readFileSync(join(ROOT, "server/crates", f), "utf8").includes(text);
  return [
    ...areas().filter((a) => names(`homy-api/tests/it/${a}.rs`)),
    ...(names("homy-models/tests/models.rs") ? ["homy-models"] : []),
  ];
}

/** What the changed files ask for, each with the file that asks: `all` when one can't be placed. */
export function relatedServer(files, its, users = usersOf) {
  const out = new Map();
  let all = null;
  const add = (names, why) => {
    for (const n of names) if (!out.has(n)) out.set(n, why);
  };
  for (const file of files) {
    // The fakes and the tiny models of the end-to-end tests: the tests that name them.
    const shared = file.match(/^(?:scripts\/(fakes\/.+)|e2e\/(fixtures\/[^/]+)\/.+)$/);
    if (shared) add(users(shared[1] ?? shared[2]), file);
    if (!file.startsWith("server/") || /\.md$|\/audit\.toml$/.test(file)) continue;
    const area = file.match(/^server\/crates\/homy-api\/tests\/it\/(\w+)\.rs$/)?.[1];
    if (area === "main") continue; // a new area: its own file is there too
    if (area) {
      add([area], file);
      continue;
    }
    // Only starts the server: the end-to-end tests go through it.
    if (file === "server/crates/homy-api/src/main.rs") {
      add(["homy-api"], file);
      continue;
    }
    // Every integration test applies every migration: beyond that, the areas in its name.
    const migration = file.match(/^server\/crates\/homy-db\/migrations\/\d+_(\w+)\.sql$/)?.[1];
    if (migration) {
      const subject = known(migration);
      const found = its.filter((s) => known(s).some((w) => subject.includes(w)));
      if (found.length === 0) all ??= file;
      add(["homy-db", "upgrades", "portability", ...found], file);
      continue;
    }
    const [, crate, path] = file.match(/^server\/crates\/([\w-]+)\/src\/(.+)\.rs$/) ?? [];
    if (!CRATES.includes(crate) || crate === "homy-db") {
      all ??= file;
      continue;
    }
    add([crate], file);
    // The module's folder names the area (apps/photos/albums.rs: photos), its file the subject.
    const parts = path.split("/").filter((p) => !["apps", "routes", "mod"].includes(p));
    const own = known(parts.at(-1) ?? "");
    const wide = parts.length > 1 ? known(parts[0]) : own;
    const found = [
      ...about(wide, own, its),
      ...its.filter((s) => known(s).some((w) => own.includes(w))),
    ];
    if (found.length === 0) all ??= file;
    add(found, file);
    if (/(^|\/)routes\//.test(path)) add(["openapi"], file);
  }
  return { tests: out, all };
}

/** The areas of a cargo test output that didn't pass. */
export const failedAreas = (output) =>
  new Set([...output.matchAll(/^test (\w+)::\S+.* \.\.\. FAILED/gm)].map((m) => m[1]));

const inServerTests = (p) => !p.endsWith(".md");
const serverNow = () => filesNow(ROOT, ["server", "scripts/fakes", "e2e/fixtures"], inServerTests);

/** Runs cargo, showing its output, and returns both. */
function cargo(args) {
  return new Promise((resolve) => {
    const child = spawn("cargo", args, { cwd: ROOT, stdio: ["ignore", "pipe", "inherit"] });
    let output = "";
    child.stdout.on("data", (d) => {
      output += d;
      process.stdout.write(d);
    });
    child.on("error", (e) => resolve({ code: 1, output: e.message }));
    child.on("close", (code) => resolve({ code: code ?? 1, output }));
  });
}

async function main() {
  const argv = process.argv.slice(2);
  const names = argv.filter((a) => !a.startsWith("--"));
  const its = areas();
  const everything = [...CRATES, ...its];
  const choose = (files) => {
    const r = relatedServer(files, its);
    return r.all ? new Map(everything.map((t) => [t, r.all])) : r.tests;
  };
  const whole = argv.includes("--all");
  const picked = whole
    ? new Map(everything.map((t) => [t, "all"]))
    : names.length > 0
      ? new Map(everything.filter((t) => names.some((n) => t.includes(n))).map((t) => [t, "asked"]))
      : choose(changedFiles());
  if (names.length > 0 && picked.size === 0)
    throw new Error(`No area is named like ${names.join(", ")}`);
  if (picked.size === 0) return console.log("This branch changes nothing the server tests cover.");
  const store = passedTests("server", serverNow());
  if (!argv.includes("--force")) {
    const all = [...picked.keys()];
    const done =
      whole || names.length > 0
        ? store.same(all)
        : store.still(all, (c) => new Set(choose(c).keys()));
    for (const t of done) picked.delete(t);
    if (done.length > 0)
      console.log(`Passed already, and nothing they are about changed since: ${done.join(", ")}.`);
    if (picked.size === 0) return;
  }
  for (const [t, why] of picked) console.log(`  ${t.padEnd(24)} ${why}`);
  console.log(`${picked.size} of ${everything.length} areas and crates.`);
  if (argv.includes("--list")) return;

  const free = await heavy();
  await seedTarget();
  const base = ["test", "--manifest-path", "server/Cargo.toml", "--no-fail-fast"];
  const keep = (passed) => {
    if (keyOf(serverNow()) === store.key) store.add(passed); // not edited meanwhile
  };
  let status = 0;
  const crates = CRATES.filter((c) => picked.has(c));
  const libs = crates.filter((c) => c !== "homy-api");
  const runs = [];
  if (libs.length > 0) runs.push([libs, [...base, ...libs.flatMap((c) => ["-p", c])]]);
  if (picked.has("homy-api"))
    runs.push([["homy-api"], [...base, "-p", "homy-api", "--lib", "--bins"]]);
  for (const [tests, args] of runs) {
    const { code } = await cargo(args);
    if (code === 0) keep(tests);
    else status = code;
  }
  const chosen = its.filter((a) => picked.has(a));
  if (chosen.length > 0) {
    const only = chosen.length === its.length ? [] : chosen.map((a) => `${a}::`);
    const { code, output } = await cargo([
      ...base,
      "-p",
      "homy-api",
      "--test",
      "it",
      "--",
      ...only,
    ]);
    const failed = failedAreas(output);
    if (code !== 0) status = code;
    // Without a summary the run crashed, and without a name the failure can't be placed.
    if (code === 0 || (/^test result: /m.test(output) && failed.size > 0))
      keep(chosen.filter((a) => !failed.has(a)));
  }
  free();
  process.exitCode = status;
}

if (import.meta.url === `file://${process.argv[1]}`) await main();
