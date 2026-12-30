// `pnpm server:related`: the server tests of what this branch changes, compared with `main`: the
// unit tests of the crates it touches and the areas of the integration tests (`tests/it`) about them.
//   pnpm server:related --list          what would run, and why
//   pnpm server:related                 run it
//   pnpm server:related photos inbox    these areas instead (part of their name)
//   pnpm server:related --force         also what passed and that no change since is about
//   pnpm server:related --all           everything (the daily `forklift full` does it on main)
// A change it can't place (what every crate uses, Cargo.lock) runs everything.
// Everything is compiled once, by one command and always for the whole workspace: with other packages
// (`-p`), cargo picks other features and compiles the outside libraries again.
import { spawn } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { about, changedFiles, VAGUE, words } from "./e2e-related.mjs";
import { passedTests } from "./passed-tests.mjs";
import { inTurn } from "./queue.mjs";
import { timing } from "./runs.mjs";
import { DECLARED, filesNow, keyOf, withDeclarations } from "./server-binary.mjs";
import { moduleUsers, serverSources } from "./uses.mjs";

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

/** The test files of a crate other than the API, which cargo builds as programs of their own. */
function testsOf(crate) {
  const dir = join(ROOT, "server/crates", crate, "tests");
  if (crate === "homy-api" || !existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((f) => f.endsWith(".rs"))
    .map((f) => f.slice(0, -3));
}

/** The areas and crates whose tests name a file. */
function usersOf(text) {
  const names = (f) => readFileSync(join(ROOT, "server/crates", f), "utf8").includes(text);
  return [
    ...areas().filter((a) => names(`homy-api/tests/it/${a}.rs`)),
    ...(names("homy-models/tests/models.rs") ? ["homy-models"] : []),
  ];
}

/** The tables a migration changes. */
export const tablesIn = (sql) => [
  ...new Set(
    [
      ...sql
        .replace(/--.*$/gm, "")
        .matchAll(
          /\b(?:TABLE|INTO|UPDATE|FROM|ON)\s+(?:IF (?:NOT )?EXISTS\s+)?(?:ONLY\s+)?([a-z]\w+)/g,
        ),
    ].map((m) => m[1]),
  ),
];
const tablesOf = (file) =>
  existsSync(join(ROOT, file)) ? tablesIn(readFileSync(join(ROOT, file), "utf8")) : [];

/** What the changed files ask for, each with the file that asks: `all` when one can't be placed. */
export function relatedServer(
  files,
  its,
  users = usersOf,
  modules = () => null,
  tables = tablesOf,
) {
  const out = new Map();
  let all = null;
  const add = (names, why) => {
    for (const n of names) if (!out.has(n)) out.set(n, why);
  };
  const visit = (file, why = file, seen = new Set()) => {
    if (seen.has(file) || file.endsWith(DECLARED)) return;
    seen.add(file);
    // The fakes and the tiny models of the end-to-end tests: the tests that name them.
    const shared = file.match(/^(?:scripts\/(fakes\/.+)|e2e\/(fixtures\/[^/]+)\/.+)$/);
    if (shared) add(users(shared[1] ?? shared[2]), why);
    if (!file.startsWith("server/") || /\.md$|\/audit\.toml$/.test(file)) return;
    const area = file.match(AREA)?.[1];
    if (area === "main") return; // a new area: its own file is there too
    if (area) return add([area], why);
    // The tests of another crate: the crate's.
    const tested = file.match(/^server\/crates\/([\w-]+)\/tests\//)?.[1];
    if (tested !== "homy-api" && CRATES.includes(tested)) return add([tested], why);
    // Only starts the server: the end-to-end tests go through it.
    if (file === "server/crates/homy-api/src/main.rs") {
      return add(["homy-api"], why);
    }
    // Every integration test applies every migration: beyond that, the areas in its name.
    const migration = file.match(/^server\/crates\/homy-db\/migrations\/\d+_(\w+)\.sql$/)?.[1];
    if (migration) {
      const subject = known(migration);
      const about = (ws) => its.filter((s) => known(s).some((w) => ws.includes(w)));
      const named = about(subject);
      // Not named after an area: those of the tables it changes.
      const found = named.length > 0 ? named : about(tables(file).flatMap(known));
      if (found.length === 0) all ??= why;
      return add(["homy-db", "upgrades", "portability", ...found], why);
    }
    const [, crate, path] = file.match(/^server\/crates\/([\w-]+)\/src\/(.+)\.rs$/) ?? [];
    if (!CRATES.includes(crate) || crate === "homy-db") {
      all ??= why;
      return;
    }
    add([crate], why);
    // The module's folder names the area (apps/photos/albums.rs: photos), its file the subject.
    const parts = path.split("/").filter((p) => !["apps", "routes", "mod"].includes(p));
    const own = known(parts.at(-1) ?? "");
    const wide = parts.length > 1 ? known(parts[0]) : own;
    const found = [
      ...about(wide, own, its),
      ...its.filter((s) => known(s).some((w) => own.includes(w))),
    ];
    add(found, why);
    if (/(^|\/)routes\//.test(path)) add(["openapi"], why);
    if (found.length > 0) {
      seen.placed = true;
      return;
    }
    // Inside a crate with one purpose: the areas about it.
    if (!path.endsWith("lib")) {
      const inside =
        crate === "homy-logs"
          ? its.filter((s) => known(s).includes("log"))
          : crate === "homy-models"
            ? users("fixtures/models").filter((s) => its.includes(s))
            : [];
      if (inside.length > 0) {
        seen.placed = true;
        return add(inside, why);
      }
    }
    // Named by no test: the tests of what uses it.
    const by = modules(file);
    if (!by) all ??= why;
    seen.followed = true;
    for (const u of by ?? []) visit(u, `${why} → ${u}`, seen);
  };
  for (const f of files) {
    const seen = new Set();
    visit(f, f, seen);
    // Modules that only use each other: no test is about them, which is no answer.
    if (seen.followed && !seen.placed) all ??= f;
  }
  return { tests: out, all };
}

/** The areas of a cargo test output that didn't pass. */
const AREA = /^server\/crates\/homy-api\/tests\/it\/(\w+)\.rs$/;

/**
 * What a whole run does again after these changes, or null for everything: when only areas of the
 * integration tests changed, those and the areas that use them. `sources` is `{ area: its code }`.
 */
export function areasIn(changed, sources) {
  const names = changed.map((f) => f.match(AREA)?.[1]);
  if (!names.every((n) => n && n !== "main")) return null;
  const out = new Set(names);
  // A Set goes on with what is added while it is read.
  for (const name of out) {
    const uses = new RegExp(`\\b(?:crate|super)::(?:${name}\\b|\\{[^;]*\\b${name}\\b)`);
    for (const [area, code] of Object.entries(sources)) if (uses.test(code)) out.add(area);
  }
  return out;
}

export const failedAreas = (output) =>
  new Set([...output.matchAll(/^test (\w+)::\S+.* \.\.\. FAILED/gm)].map((m) => m[1]));

const inServerTests = (p) => !p.endsWith(".md");
const serverNow = () =>
  withDeclarations(
    ROOT,
    filesNow(ROOT, ["server", "scripts/fakes", "e2e/fixtures"], inServerTests),
  );

/** The test programs in cargo's messages (`--message-format=json`): `{ crate, target, path, dir }`. */
export const programs = (output) =>
  output
    .split("\n")
    .filter((l) => l.startsWith('{"reason":"compiler-artifact"'))
    .map((l) => JSON.parse(l))
    .filter((m) => m.executable && m.profile.test)
    .map((m) => {
      const dir = dirname(m.manifest_path);
      return { crate: basename(dir), target: m.target.name, path: m.executable, dir };
    });

/** Runs a command, showing its output unless `quiet`, and returns both. */
function run(command, args, { quiet = false, ...options } = {}) {
  return new Promise((resolve) => {
    const child = spawn(command, args, {
      cwd: ROOT,
      stdio: ["ignore", "pipe", "inherit"],
      ...options,
    });
    let output = "";
    child.stdout.on("data", (d) => {
      output += d;
      if (!quiet) process.stdout.write(d);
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
  const modules = moduleUsers(() => serverSources(ROOT));
  const choose = (files) => {
    const r = relatedServer(files, its, usersOf, modules);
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
    const code = Object.fromEntries(
      its.map((a) => [
        a,
        readFileSync(join(ROOT, `server/crates/homy-api/tests/it/${a}.rs`), "utf8"),
      ]),
    );
    const done = store.still(
      all,
      whole || names.length > 0 ? (c) => areasIn(c, code) : (c) => new Set(choose(c).keys()),
    );
    for (const t of done) picked.delete(t);
    if (done.length > 0)
      console.log(`Passed already, and nothing they are about changed since: ${done.join(", ")}.`);
    if (picked.size === 0) return;
  }
  for (const [t, why] of picked) console.log(`  ${t.padEnd(24)} ${why}`);
  console.log(`${picked.size} of ${everything.length} areas and crates.`);
  if (argv.includes("--list")) return;

  const time = timing("server", picked.size);
  if (!(await inTurn({ name: "server-related", expected: time.expected }))) return;
  const keep = (passed) => {
    if (keyOf(serverNow()) === store.key) store.add(passed); // not edited meanwhile
  };
  const crates = CRATES.filter((c) => picked.has(c));
  const chosen = its.filter((a) => picked.has(a));
  const targets = [
    ...(crates.length > 0 ? ["--lib", "--bins"] : []),
    ...(chosen.length > 0 ? ["--test", "it"] : []),
    ...crates.flatMap((c) => testsOf(c).flatMap((t) => ["--test", t])),
  ];
  const manifest = ["--manifest-path", "server/Cargo.toml"];
  const built = await run(
    "cargo",
    [
      "test",
      ...manifest,
      "--workspace",
      "--no-run",
      ...targets,
      "--message-format",
      "json-render-diagnostics",
    ],
    { quiet: true },
  );
  time.done("compiled");
  let status = built.code;
  if (status === 0) {
    const all = programs(built.output);
    const start = (p, only = []) => {
      console.log(`\n${p.crate}: ${p.target}`);
      // As cargo does: from the crate's folder.
      const env = { ...process.env, CARGO_MANIFEST_DIR: p.dir };
      return run(p.path, only, { cwd: p.dir, env });
    };
    for (const c of crates) {
      const mine = all.filter((p) => p.crate === c && !(c === "homy-api" && p.target === "it"));
      if (mine.length === 0) throw new Error(`No test program was built for ${c}`);
      let ok = true;
      for (const p of mine) {
        const { code } = await start(p);
        if (code !== 0) {
          ok = false;
          status = code;
        }
      }
      if (ok) keep([c]);
    }
    if (chosen.length > 0) {
      const it = all.find((p) => p.crate === "homy-api" && p.target === "it");
      if (!it) throw new Error("The integration tests were not built");
      const only = chosen.length === its.length ? [] : chosen.map((a) => `${a}::`);
      const { code, output } = await start(it, only);
      const failed = failedAreas(output);
      if (code !== 0) status = code;
      // Without a summary the run crashed, and without a name the failure can't be placed.
      if (code === 0 || (/^test result: /m.test(output) && failed.size > 0))
        keep(chosen.filter((a) => !failed.has(a)));
    }
  }
  time.done("tested");
  time.end(status === 0);
  process.exitCode = status;
}

if (import.meta.url === `file://${process.argv[1]}`) await main();
