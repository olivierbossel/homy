// `pnpm e2e:related`: the end-to-end tests of what this branch changes, compared with `main`
// (commits and uncommitted work), on ports and a database of their own so that sessions never meet.
//   pnpm e2e:related --list        what would run, and why
//   pnpm e2e:related               run it
//   pnpm e2e:related inbox photos  these spec files instead (part of their name)
//   pnpm e2e:related --force       also the ones that passed and that no change since is about
//   pnpm e2e:related … -- --headed anything after `--` goes to Playwright
//   pnpm e2e:related --all         every spec file, the same way
// The whole suite runs in the background (`forklift full`) and at release.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { passedTests } from "./passed-tests.mjs";
import { inTurn } from "./queue.mjs";
import { timing } from "./runs.mjs";
import {
  DECLARED,
  filesNow,
  inBinary,
  keyOf,
  mainCheckout,
  serverBinary,
  withDeclarations,
} from "./server-binary.mjs";
import { declares, isGenerated, moduleUsers, onlyDeclares, serverSources } from "./uses.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const APP = "apps/homy/src/";

/** Walk every page: what a shared component, style or hook can break. */
export const GUARDS = ["comfortable-ui", "cursor", "keyboard", "long-pages"];
/** The two that measure each page, for a change of one page. */
const PAGE_GUARDS = ["comfortable-ui", "long-pages"];

/** Beyond this many pages, what uses a component is everybody. */
const MANY_PAGES = 4;

/** Words in file names whose tests have another name. */
const ALIAS = {
  money: ["account", "budget", "invoice", "subscription"],
  merchant: ["money"],
  planning: ["money"],
  company: ["money"],
  tax: ["money"],
  webdav: ["file"],
  sheet: ["drawer"],
  login: ["auth"],
  register: ["auth"],
  session: ["auth", "household"],
  router: ["auth", "household"],
  provider: ["auth", "household"],
  share: ["link"],
  household: ["household", "member"],
  model: ["local"],
  report: ["problem"],
  portable: ["portability"],
  face: ["photo"],
};
/** Words that say nothing about the area. */
export const VAGUE = new Set(
  "page today manifest index mod tool lib main src app route helper test type util item list view sync device link ui".split(
    " ",
  ),
);

const singular = (w) =>
  w.endsWith("ies") ? `${w.slice(0, -3)}y` : w.length > 3 ? w.replace(/s$/, "") : w;
export const words = (name) =>
  name
    .replace(/\.[a-z.]+$/, "")
    .split(/[-_/]/)
    .map(singular)
    .filter((w) => w && !/^\d+$/.test(w));

/** Specs about these words. In an area with many, those of the file's own subject and the main one. */
export function about(area, own, specs) {
  const wide = new Set([...area, ...area.flatMap((w) => ALIAS[w] ?? [])]);
  const found = specs.filter((s) =>
    words(s).some((w, i) => wide.has(w) && (i === 0 || w !== "setting")),
  );
  if (found.length <= 4) return found;
  // A file named by its area alone (photo-picture) has it first, then its subject.
  const wider = own.length > 1 && own.every((w) => area.includes(w)) ? own.slice(0, 1) : area;
  const narrow = found.filter((s) => words(s).some((w) => own.includes(w) && !wider.includes(w)));
  if (narrow.length === 0) return found;
  const first = found.filter((s) => words(s).length === 1);
  return [...new Set([...narrow, ...first])];
}

/**
 * The specs to run for the changed files, each with the file that asks for it.
 * `pagesOf(file)` gives the pages that use a component or a hook, `usersOf(file)` the server files
 * that use a module (null: everybody), `subjectsOf(file)` the words around what changed in a page,
 * `openersOf(file)` the specs that open the part loaded on demand that a component belongs to
 * (`pagesOf` leaves out the pages that only reach it that way).
 */
export function related(
  files,
  specs,
  pagesOf = () => [],
  { usersOf = () => null, subjectsOf = () => [], openersOf = () => [] } = {},
) {
  const out = new Map();
  const unknown = [];
  const add = (names, why) => {
    for (const n of names) if (specs.includes(n) && !out.has(n)) out.set(n, why);
  };
  const visit = (file, why = file, seen = new Set()) => {
    if (seen.has(file)) return;
    seen.add(file);
    if (isGenerated(file) || file.endsWith(DECLARED)) return;
    const spec = file.match(/^e2e\/tests\/(.+)\.spec\.ts$/);
    if (spec) return add([spec[1]], why);
    if (/^e2e\/tests\//.test(file)) {
      const name = file.replace(/^.*\/|\.ts$/g, "");
      return add(
        specs.filter((s) => usesHelper(s, name)),
        why,
      );
    }
    // Checked by lint, types, unit and server tests, or not part of what runs.
    if (
      /\.(md|test\.\w+)$|^(openspec|dev|docs|\.github|apps\/site)\/|\/tests\/|\/i18n\//.test(file)
    )
      return;
    // What starts these tests, not what the pages are made of: one that signs in shows that it works.
    if (/^scripts\/(?!fakes\/)/.test(file)) return add(["auth"], why);
    if (/^(package\.json|pnpm-lock\.yaml|scripts\/|e2e\/)|Cargo\.(toml|lock)$/.test(file))
      return add([...GUARDS, "auth"], why);
    if (/^apps\/server\/(src|public)\/|^apps\/server\/[^/]+$/.test(file))
      return add(["server-app"], why);
    if (!/^(apps\/homy\/src|packages|server)\//.test(file)) return;

    const app = file.match(/(?:^|\/)apps\/(?!homy\/)([\w-]+?)(?:\.\w+$|\/)/)?.[1];
    const base = words(file.split("/").pop()).filter((w) => !VAGUE.has(w));
    const folder = file.match(/(?:routes|crates\/homy-core\/src)\/([\w-]+)\//)?.[1];
    const area = app ? words(app) : folder && folder !== "apps" ? words(folder) : base;
    let found = about(area, base, specs);
    // No test is about this file's own subject (an app's main page has none): what changed in it says.
    // Not for a page outside the apps (share-page): its name is its subject, and all of these open it.
    if (found.length > 4 && !/^apps\/homy\/src\/routes\/[^/]+$/.test(file))
      if (found.length === about(area, [], specs).length)
        found = about(
          area,
          subjectsOf(file).filter((w) => !VAGUE.has(w)),
          specs,
        );
    add(found, why);
    if (found.length > 0 || file.startsWith(APP)) seen.placed = true;

    if (file.startsWith(APP)) {
      const inside = file.slice(APP.length);
      if (/^(apps|routes)\/./.test(inside) && inside !== "apps/index.ts") {
        if (/\.(tsx|css)$/.test(file)) add(PAGE_GUARDS, why);
      } else {
        const follow = /^components\/(?!ui\/|shell\/)/.test(inside);
        const pages = follow ? pagesOf(file) : [];
        const openers = follow ? openersOf(file) : [];
        if (openers.length > 0) add([...openers, ...PAGE_GUARDS], why);
        if (pages.length > MANY_PAGES || pages.length + openers.length === 0) add(GUARDS, why);
        else for (const p of pages) visit(p, `${why} → ${p}`, seen);
        if (inside === "components/ui/dialog.tsx") add(["modals", "drawers"], why);
        if (inside === "components/ui/sheet.tsx") add(["drawers"], why);
      }
    } else if (found.length === 0) {
      // Named by no test: the tests of what uses it.
      const onServer = file.startsWith("server/");
      const users = onServer ? usersOf(file) : pagesOf(file);
      const openers = onServer ? [] : openersOf(file);
      if (users && users.length + openers.length > 0 && users.length <= MANY_PAGES) {
        seen.followed = true;
        if (openers.length > 0) {
          seen.placed = true;
          add([...openers, ...PAGE_GUARDS], why);
        }
        for (const u of users) visit(u, `${why} → ${u}`, seen);
        return;
      }
      add([...GUARDS, "auth"], why);
      unknown.push(file);
    }
  };
  for (const f of files) {
    const seen = new Set();
    visit(f, f, seen);
    // Modules that only use each other: no test is about them, which is no answer.
    if (seen.followed && !seen.placed && !unknown.includes(f)) {
      add([...GUARDS, "auth"], f);
      unknown.push(f);
    }
  }
  return { specs: out, unknown };
}

const TESTS = join(ROOT, "e2e", "tests");
function usesHelper(spec, helper) {
  // `helpers` and `test` serve every spec: a change there shows in the guards.
  if (["helpers", "test"].includes(helper)) return GUARDS.includes(spec);
  return readFileSync(join(TESTS, `${spec}.spec.ts`), "utf8").includes(`"./${helper}"`);
}

/** The sources under a folder, `{ path: text }`. */
function sourcesIn(dir) {
  const out = {};
  for (const f of readdirSync(dir, { recursive: true }))
    if (/\.tsx?$/.test(f)) out[f.replaceAll("\\", "/")] = readFileSync(join(dir, f), "utf8");
  return out;
}

/**
 * Who shows a component, or what a file of `packages/core` exports, directly or through others:
 * - `pagesOf(file)`: the pages (apps/, routes/);
 * - `openersOf(file)`: the specs that open the part it belongs to, when that part is loaded on demand
 *   (`lazy(() => import(…))`, as the editors are). The pages that hold such a part don't run it until
 *   somebody opens it, so they aren't asked. A spec opens it when it names one of its `data-testid`;
 *   when none does, or a helper does for many, nobody can tell and the pages count as usual.
 * `app`, `core` and `tests` are `{ path: text }`, from their own folders.
 */
export function componentUsers({
  app = sourcesIn(join(ROOT, APP)),
  core = sourcesIn(join(ROOT, "packages/core/src")),
  tests = sourcesIn(TESTS),
} = {}) {
  const bare = (f) => f.replace(/\.tsx?$/, "");
  const users = new Map(); // module → who imports it
  const holders = new Map(); // module → who loads it on demand
  const parts = new Map(); // file → what it loads on demand
  const put = (map, key, value) => map.set(key, [...(map.get(key) ?? []), value]);
  for (const [f, text] of Object.entries(app))
    for (const [, how, name] of text.matchAll(/(from |import\()"([^"]+)"/g)) {
      const at = name.startsWith("@/")
        ? name.slice(2)
        : name.startsWith(".")
          ? join(dirname(f), name)
          : null;
      if (!at) continue;
      put(how === "import(" ? holders : users, at, f);
      if (how === "import(") put(parts, bare(f), at);
    }
  const isPage = (f) => /^(apps|routes)\/./.test(f);

  /** The specs that open a module loaded on demand; none when nobody can tell. */
  const opening = (module) => {
    const text = app[`${module}.tsx`] ?? app[`${module}.ts`] ?? "";
    const ids = [...text.matchAll(/data-testid="([^"]+)"/g)].map((m) => `"${m[1]}"`);
    const naming = Object.keys(tests).filter((t) => ids.some((id) => tests[t].includes(id)));
    if (naming.some((t) => !t.endsWith(".spec.ts"))) return [];
    return naming.map((t) => t.slice(0, -".spec.ts".length));
  };

  const find = (file) => {
    const pages = new Set();
    const openers = new Set();
    const beside = new Set(); // those of the parts in the file's own folder, or above it
    const seen = new Set();
    const open = (module, specs) => {
      for (const s of specs) {
        openers.add(s);
        if (file.startsWith(`${APP}${dirname(module)}/`)) beside.add(s);
      }
    };
    let queue = [];
    if (file.startsWith(APP)) queue = [file.slice(APP.length)];
    else {
      // Shared logic (packages/core): the files that name what it exports.
      const own = file.match(/^packages\/core\/src\/(.+\.tsx?)$/)?.[1];
      const names = [
        ...(core[own] ?? "").matchAll(
          /^export (?:async )?(?:const|function|class|type|interface) (\w+)/gm,
        ),
      ].map((m) => m[1]);
      if (names.length === 0) return { pages, openers };
      const any = new RegExp(`\\b(?:${names.join("|")})\\b`);
      // Used by other hooks too: what they serve isn't followed, so nobody can tell.
      for (const [f, text] of Object.entries(core))
        if (f !== own && !/\.test\.|(^|\/)i18n\//.test(f) && any.test(text))
          return { pages, openers };
      for (const [f, text] of Object.entries(app))
        if (any.test(text))
          if (isPage(f)) pages.add(APP + f);
          else queue.push(f);
    }
    while (queue.length > 0) {
      const at = bare(queue.pop());
      if (seen.has(at)) continue;
      seen.add(at);
      // What only holds such parts (the editor's host) shows nothing before one opens either.
      const held = (parts.get(at) ?? []).map(opening);
      if (held.length > 0 && held.every((s) => s.length > 0)) {
        open(at, held.flat());
        continue;
      }
      const opened = holders.has(at) ? opening(at) : [];
      open(at, opened);
      const next = [
        ...(users.get(at) ?? []),
        ...(opened.length > 0 ? [] : (holders.get(at) ?? [])),
      ];
      for (const u of next)
        if (isPage(u)) pages.add(APP + u);
        else queue.push(u);
    }
    // Shown on many pages (a menu, a color picker): these parts are nothing special to it.
    return { pages, openers: pages.size > MANY_PAGES ? beside : openers };
  };
  return {
    pagesOf: (file) => [...find(file).pages],
    openersOf: (file) => [...find(file).openers].sort(),
  };
}

/** The only tests that a change of corners, or of colors, can break: they measure them. */
export const LOOKS = { corners: "drawers", colors: "quiet-navigation" };
const CORNERS = [
  [
    /(?<![\w-])(rounded(?:-(?:[trblse]|[tb][lr]|[se][se]))?)-(?:none|xs|sm|[234]?xl|md|lg|full|\[[^\]\s]+\])(?![\w-])/g,
    "$1-*",
  ],
  [/((?:--radius|border(?:-\w+)*-radius)\s*:)[^;}]+/g, "$1 *"],
];
// Not `transparent`, which hides, nor `destructive`, which says something and is looked for.
const COLORS = [
  [
    /(?<![\w-])(bg|text|border|ring|fill|stroke|outline)-(?:background|foreground|(?:card|popover|primary|secondary|muted|accent|brand|sidebar|panel)(?:-(?:foreground|accent|accent-foreground|soft|strong))?)(?:\/\d+)?(?![\w-])/g,
    "$1-*",
  ],
  [/(--[\w-]+\s*:\s*)(?:oklch\([^()/]*\)|#[\da-f]{6}|#[\da-f]{3})(?=\s*;)/gi, "$1*"],
];
const without = (text, rules) => rules.reduce((t, [from, to]) => t.replace(from, to), text);

/**
 * What changed between two versions of a file of the app when it is nothing but the value of its
 * corners or colors (names in `LOOKS`), or null when anything else did.
 */
export function onlyLooks(before, after) {
  if (without(before, [...CORNERS, ...COLORS]) !== without(after, [...CORNERS, ...COLORS]))
    return null;
  return [
    ...(without(before, COLORS) === without(after, COLORS) ? [] : ["corners"]),
    ...(without(before, CORNERS) === without(after, CORNERS) ? [] : ["colors"]),
  ];
}

/** The words of the names around what this branch changes in a file: lines, and their function. */
export function subjectsIn(diff) {
  const lines = diff.split("\n").filter((l) => /^(@@|[+-](?![+-]{2} ))/.test(l));
  const names =
    lines
      .join("\n")
      .replace(/^@@.*?@@/gm, "")
      .match(/[A-Za-z]{3,}/g) ?? [];
  const parts = names.flatMap((n) => n.split(/(?<=[a-z])(?=[A-Z])/));
  return [...new Set(parts.map((w) => singular(w.toLowerCase())))];
}
const subjectsOf = (file) =>
  subjectsIn(
    execFileSync("git", ["diff", "-U0", branchedAt(), "--", file], {
      cwd: ROOT,
      maxBuffer: 1 << 26,
    }).toString(),
  );

/** Where this branch left `main`. */
const branchedAt = () =>
  execFileSync("git", ["merge-base", "HEAD", process.env.E2E_BASE ?? "main"], { cwd: ROOT })
    .toString()
    .trim();

/** Sets apart the changed files that only got other corners or colors: `[file, looks]`. */
function looksApart(files) {
  const from = branchedAt();
  const looks = new Map();
  for (const f of files) {
    if (!f.startsWith(APP) || !/\.(tsx?|css)$/.test(f) || !existsSync(join(ROOT, f))) continue;
    let before;
    try {
      before = execFileSync("git", ["show", `${from}:${f}`], {
        cwd: ROOT,
        stdio: ["ignore", "pipe", "ignore"],
      }).toString();
    } catch {
      continue; // a new file
    }
    const only = onlyLooks(before, readFileSync(join(ROOT, f), "utf8"));
    if (only) looks.set(f, only);
  }
  return looks;
}

/** What this branch changes. Files where only modules are declared are left out: they ask nothing. */
export function changedFiles() {
  const git = (...a) =>
    execFileSync("git", a, { cwd: ROOT }).toString().split("\n").filter(Boolean);
  const base = process.env.E2E_BASE ?? "main";
  const [from] = git("merge-base", "HEAD", base);
  return [
    ...new Set([
      ...git("diff", "--name-only", from),
      ...git("ls-files", "--others", "--exclude-standard"),
    ]),
  ]
    .filter((f) => {
      if (!declares(f) || !existsSync(join(ROOT, f))) return true;
      try {
        const before = execFileSync("git", ["show", `${from}:${f}`], {
          cwd: ROOT,
          stdio: ["ignore", "pipe", "ignore"],
          maxBuffer: 1 << 26,
        }).toString();
        return !onlyDeclares(before, readFileSync(join(ROOT, f), "utf8"));
      } catch {
        return true; // a new file
      }
    })
    .sort();
}

/** Whether a file can change what an end-to-end test sees: documents and other tests can't. */
export const inTests = (path) =>
  inBinary(path) && !/\.md$|\.test\.\w+$|^apps\/homy\/src-tauri\//.test(path);

/** The code the end-to-end tests run on: they give the same result until it changes. */
const codeNow = (root = ROOT) =>
  withDeclarations(
    root,
    filesNow(
      root,
      ["apps/homy", "packages", "server", "e2e", "scripts/fakes", "package.json", "pnpm-lock.yaml"],
      inTests,
    ),
  );
export const codeKey = (root = ROOT) => keyOf(codeNow(root));

/**
 * The spec files of a Playwright JSON report whose every test ran and passed, whatever the others
 * did. One that needed a retry, or that a stopped run never reached, doesn't count.
 */
export function passedIn(report, specs) {
  if (report.errors?.length > 0) return [];
  const ok = new Map();
  const visit = (suite) => {
    for (const { file, tests } of suite.specs ?? [])
      for (const t of tests) {
        const name = basename(file).replace(/\.spec\.ts$/, "");
        const good =
          t.status === "expected" || (t.status === "skipped" && t.expectedStatus === "skipped");
        ok.set(name, (ok.get(name) ?? true) && good);
      }
    for (const s of suite.suites ?? []) visit(s);
  };
  for (const s of report.suites ?? []) visit(s);
  return specs.filter((s) => ok.get(s));
}

/**
 * What a whole run does again after these changes, or null for everything. A spec file is only about
 * itself, so the repair of one leaves the passes of the others; any other file may reach every test.
 */
export function specsIn(changed) {
  const names = changed.map((f) => f.match(/^e2e\/tests\/([\w-]+)\.spec\.ts$/)?.[1]);
  return names.every(Boolean) ? new Set(names) : null;
}

/** Free ports, all held until every one is found. */
async function freePorts(n) {
  const servers = await Promise.all(
    Array.from(
      { length: n },
      () =>
        new Promise((resolve, reject) => {
          const s = createServer().once("error", reject);
          s.listen(0, "127.0.0.1", () => resolve(s));
        }),
    ),
  );
  const ports = servers.map((s) => s.address().port);
  await Promise.all(servers.map((s) => new Promise((r) => s.close(r))));
  return ports;
}

async function main() {
  const argv = process.argv.slice(2);
  const cut = argv.indexOf("--");
  const own = cut < 0 ? argv : argv.slice(0, cut);
  const extra = cut < 0 ? [] : argv.slice(cut + 1);
  const list = own.includes("--list");
  const names = own.filter((a) => !a.startsWith("--"));
  const all = readdirSync(TESTS)
    .filter((f) => f.endsWith(".spec.ts"))
    .map((f) => f.slice(0, -".spec.ts".length));

  const usersOf = moduleUsers(() => serverSources(ROOT));
  let picked;
  if (own.includes("--all")) picked = new Map(all.map((s) => [s, "all"]));
  else if (names.length > 0) {
    picked = new Map(all.filter((s) => names.some((n) => s.includes(n))).map((s) => [s, "asked"]));
    if (picked.size === 0) throw new Error(`No spec file is named like ${names.join(", ")}`);
  } else {
    const changed = changedFiles();
    const looks = looksApart(changed);
    const { pagesOf, openersOf } = componentUsers();
    const r = related(
      changed.filter((f) => !looks.has(f)),
      all,
      pagesOf,
      { usersOf, subjectsOf, openersOf },
    );
    picked = r.specs;
    for (const [f, only] of looks)
      for (const l of only)
        if (!picked.has(LOOKS[l])) picked.set(LOOKS[l], `${f} (only ${only.join(" and ")})`);
    for (const f of r.unknown) console.log(`No test named after ${f}: only the general ones run.`);
  }
  if (picked.size === 0) return console.log("Nothing this branch changes has end-to-end tests.");
  const store = passedTests("e2e", codeNow());
  if (!own.includes("--force") && extra.length === 0) {
    // What was asked for by name, and the whole suite, only skip what passed on this very code, other
    // spec files aside: the whole suite is there to catch what the choice by file names misses.
    const exact = own.includes("--all") || names.length > 0;
    const components = exact ? null : componentUsers();
    const picks = (changed) => {
      const r = related(changed, all, components.pagesOf, {
        usersOf,
        openersOf: components.openersOf,
      });
      return r.unknown.length > 0 ? null : new Set(r.specs.keys());
    };
    const done = store.still([...picked.keys()], exact ? specsIn : picks);
    for (const s of done) picked.delete(s);
    if (done.length > 0)
      console.log(`Passed already, and nothing they are about changed since: ${done.join(", ")}.`);
    if (picked.size === 0) return;
  }
  for (const [s, why] of [...picked].sort()) console.log(`  ${s.padEnd(24)} ${why}`);
  console.log(`${picked.size} of ${all.length} spec files.`);
  if (list) return;

  const time = timing("e2e", picked.size);
  if (!(await inTurn({ name: "e2e-related", expected: time.expected }))) return;
  const { loadEnv, psql } = await import("./dev-server.mjs");
  const envFile = join(mainCheckout(), ".env");
  const saved =
    existsSync(envFile) && readFileSync(envFile, "utf8").match(/^\s*DATABASE_URL\s*=\s*(.*?)\s*$/m);
  const url = new URL(
    loadEnv().DATABASE_URL ??
      (saved ? saved[1].replace(/^["']|["']$/g, "") : "postgres://homy:homy@localhost:5433/homy"),
  );
  const db = `homy_e2e_run_${process.pid}`;
  url.pathname = `/${db}`;
  const data = mkdtempSync(join(tmpdir(), "homy-e2e-"));
  const binary = serverBinary();
  time.done("compiled");
  const [api, telegram, imap, smtp, app, serverApp] = await freePorts(6);
  const env = {
    ...process.env,
    E2E_SERVER: binary,
    E2E_DATABASE_URL: url.toString(),
    E2E_DATA_DIR: data,
    E2E_API_PORT: String(api),
    E2E_TELEGRAM_PORT: String(telegram),
    E2E_IMAP_PORT: String(imap),
    E2E_SMTP_PORT: String(smtp),
    E2E_APP_URL: `http://localhost:${app}`,
    E2E_SERVER_APP_URL: `http://localhost:${serverApp}`,
    E2E_WORKERS: process.env.E2E_WORKERS ?? "3",
  };
  let child;
  let stopped = false;
  const start = (...args) =>
    new Promise((resolve) => {
      if (stopped) return resolve(1);
      child = spawn(...args);
      child.on("error", () => resolve(1));
      child.on("exit", (code) => resolve(code ?? 1));
    });
  const report = join(data, "report.json");
  const run = async (specs, projects) => {
    rmSync(report, { force: true });
    const code = await start(
      "pnpm",
      [
        "exec",
        "playwright",
        "test",
        ...specs.map((s) => `tests/${s}.spec.ts`),
        ...projects.map((p) => `--project=${p}`),
        "--no-deps",
        ...(extra.length === 0 ? ["--reporter=list,json"] : extra),
      ],
      {
        cwd: join(ROOT, "e2e"),
        stdio: "inherit",
        env: { ...env, PLAYWRIGHT_JSON_OUTPUT_FILE: report },
      },
    );
    // Those that passed are kept even when others failed, unless the code was edited meanwhile.
    if (extra.length === 0 && !stopped && existsSync(report) && codeKey() === store.key)
      store.add(passedIn(JSON.parse(readFileSync(report, "utf8")), specs));
    return code;
  };
  let status = 0;
  // Let Playwright stop its servers, then clean up.
  for (const sig of ["SIGINT", "SIGTERM"])
    process.on(sig, () => {
      stopped = true;
      child?.kill(sig);
    });
  psql(url, `CREATE DATABASE ${db}`);
  try {
    const isAdmin = (s) => /admin$/.test(s);
    const normal = [...picked.keys()].filter((s) => !isAdmin(s));
    const admin = [...picked.keys()].filter(isAdmin);
    if (normal.length > 0) status = await run(normal, ["desktop", "mobile"]);
    // They change the installation, so never next to the others.
    if (admin.length > 0) status = (await run(admin, ["admin"])) || status;
  } finally {
    psql(url, `DROP DATABASE IF EXISTS ${db} WITH (FORCE)`);
    rmSync(data, { recursive: true, force: true });
    time.done("tested");
    time.end(!stopped);
  }
  process.exitCode = status;
}

if (import.meta.url === `file://${process.argv[1]}`) await main();
