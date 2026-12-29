import assert from "node:assert/strict";
import { readdirSync } from "node:fs";
import { test } from "node:test";
import { GUARDS, inTests, LOOKS, onlyLooks, related, subjectsIn } from "./e2e-related.mjs";
import { inBinary } from "./server-binary.mjs";

const specs = readdirSync(new URL("../e2e/tests", import.meta.url))
  .filter((f) => f.endsWith(".spec.ts"))
  .map((f) => f.replace(".spec.ts", ""));
const pick = (files, pagesOf) => [...related(files, specs, pagesOf).specs.keys()].sort();
const has = (picked, ...names) => {
  for (const n of names) assert.ok(picked.includes(n), `${n} in ${picked}`);
};

test("every guard exists", () => has(specs, ...GUARDS, ...Object.values(LOOKS)));

test("other corners or colors, and nothing else, are told apart", () => {
  const is = (a, b, looks) => assert.deepEqual(onlyLooks(a, b), looks, `${a} → ${b}`);
  is('"p-2 rounded-xl"', '"p-2 rounded-[0.75rem]"', ["corners"]);
  is("--radius: 1rem;", "--radius: 0.625rem;", ["corners"]);
  is('"bg-muted/50"', '"bg-accent"', ["colors"]);
  is("--ink: oklch(0.2 0 0);", "--ink: oklch(0.3 0 0);", ["colors"]);
  is('"rounded-lg bg-muted"', '"rounded-md bg-card"', ["corners", "colors"]);
});

test("what can hide, move or cover something is more than looks", () => {
  for (const [a, b] of [
    ['"rounded-xl p-2"', '"rounded-lg p-3"'],
    ['"text-sm"', '"text-lg"'],
    ['"border-2"', '"border-4"'],
    ['"rounded-xl"', '""'],
    ['"text-foreground"', '"text-transparent"'],
    ['"bg-destructive"', '"bg-primary"'],
    ["--ink: oklch(0.2 0 0);", "--ink: oklch(0.2 0 0 / 0%);"],
    ["--control: 2.75rem;", "--control: 2rem;"],
    ["if (a) save();", "if (b) save();"],
  ])
    assert.equal(onlyLooks(a, b), null, `${a} → ${b}`);
});

test("a page asks for its app's tests, not the others'", () => {
  const p = pick(["apps/homy/src/apps/contacts/page.tsx"]);
  has(p, "contacts", "contacts-books", "comfortable-ui", "long-pages");
  assert.ok(!p.includes("photos") && !p.includes("calendar"));
});

test("a file about one subject narrows a large app", () => {
  const p = pick(["apps/homy/src/apps/photos/album-picker.tsx"]);
  has(p, "photo-albums", "photos");
  assert.ok(!p.includes("photo-compression"));
});

test("money's tests have the names of its parts", () =>
  has(pick(["server/crates/homy-core/src/apps/money/mod.rs"]), "accounts", "budget", "invoices"));

test("the server and the hooks of an app count too", () => {
  has(pick(["server/crates/homy-api/src/routes/apps/shopping.rs"]), "shopping");
  has(pick(["packages/core/src/apps/chores.ts"]), "chores");
});

test("what every page uses asks for the tests that walk every page", () => {
  has(pick(["apps/homy/src/index.css"]), ...GUARDS);
  has(pick(["apps/homy/src/components/ui/sheet.tsx"]), "drawers", ...GUARDS);
  has(pick(["pnpm-lock.yaml"]), "auth", ...GUARDS);
  has(pick(["apps/homy/src/router.tsx"]), "auth", "households");
});

test("a script asks for one test that starts everything; the fake services for more", () => {
  assert.deepEqual(pick(["scripts/heavy.mjs", "scripts/clean.mjs"]), ["auth"]);
  has(pick(["scripts/fakes/imap.mjs"]), "auth", ...GUARDS);
});

test("the website and the demo data ask for nothing: the app has none of them", () =>
  assert.deepEqual(pick(["apps/site/src/pages/index.astro", "dev/demo/index.ts"]), []));

test("a component asks for the pages that use it", () => {
  const p = pick(["apps/homy/src/components/picker.tsx"], () => ["apps/homy/src/routes/inbox.tsx"]);
  has(p, "inbox");
  assert.ok(!p.includes("cursor"));
});

test("a server file no test is named after is reported, and still tested", () => {
  const r = related(["server/crates/homy-db/src/pool.rs"], specs);
  assert.equal(r.unknown.length, 1);
  has([...r.specs.keys()], ...GUARDS);
});

test("the generated client and module declarations ask for nothing, and are known", () => {
  const files = [
    "packages/api-client/openapi.json",
    "packages/api-client/src/schema.d.ts",
    "server/crates/homy-core/src/lib.rs#modules",
  ];
  const r = related(files, specs);
  assert.deepEqual([[...r.specs.keys()], r.unknown], [[], []]);
});

test("an app's main page asks for the tests of what changed in it", () => {
  const page = "apps/homy/src/apps/photos/page.tsx";
  const all = pick([page]);
  const words = (list) =>
    [...related([page], specs, undefined, { subjectsOf: () => list }).specs.keys()].sort();
  const p = words(["album"]);
  has(p, "photo-albums", "photos", "comfortable-ui", "long-pages");
  assert.ok(!p.includes("photo-compression"));
  assert.deepEqual(words(["nothing"]), all, "no test is about it: all of the app's");
});

test("the subjects are the names in the changed lines and their function", () => {
  const diff = `--- a/apps/x/Hidden.tsx
+++ b/apps/x/Hidden.tsx
@@ -1,0 +2 @@ function ShareAlbum() {
+  const timeline = useCompression();`;
  const found = subjectsIn(diff);
  has(found, "album", "share", "timeline", "compression");
  assert.ok(!found.includes("hidden"));
});

test("sharing asks for the tests of links, not every test of files", () => {
  const p = pick(["packages/core/src/hooks/file-shares.ts"]);
  has(p, "files-share", "files");
  assert.ok(!p.includes("files-webdav"));
});

test("a server file named by no test asks for the tests of what uses it", () => {
  const users = { usersOf: () => ["server/crates/homy-core/src/apps/shopping/mod.rs"] };
  const r = related(["server/crates/homy-core/src/xyz.rs"], specs, undefined, users);
  assert.deepEqual([[...r.specs.keys()], r.unknown], [["shopping"], []]);
});

test("a spec runs itself; documents, translations and unit tests run nothing", () => {
  assert.deepEqual(pick(["e2e/tests/voice.spec.ts"]), ["voice"]);
  assert.deepEqual(
    pick([
      "DESIGN.md",
      "openspec/specs/x/spec.md",
      "packages/core/src/i18n/fr.ts",
      "packages/core/src/files.test.ts",
    ]),
    [],
  );
});

test("the integration tests are not part of the API's binary", () => {
  assert.equal(inBinary("server/crates/homy-api/tests/it/photos.rs"), false);
  assert.equal(inBinary("server/crates/homy-api/src/main.rs"), true);
});

test("documents and other tests don't ask for a new run; code and end-to-end tests do", () => {
  for (const f of [
    "e2e/README.md",
    "packages/core/src/files.test.ts",
    "server/crates/a/tests/it/x.rs",
  ])
    assert.equal(inTests(f), false, f);
  for (const f of [
    "apps/homy/src/index.css",
    "e2e/tests/inbox.spec.ts",
    "server/crates/a/src/x.rs",
  ])
    assert.equal(inTests(f), true, f);
});
