import assert from "node:assert/strict";
import { readdirSync } from "node:fs";
import { test } from "node:test";
import { GUARDS, inTests, related } from "./e2e-related.mjs";
import { inBinary } from "./server-binary.mjs";

const specs = readdirSync(new URL("../e2e/tests", import.meta.url))
  .filter((f) => f.endsWith(".spec.ts"))
  .map((f) => f.replace(".spec.ts", ""));
const pick = (files, pagesOf) => [...related(files, specs, pagesOf).specs.keys()].sort();
const has = (picked, ...names) => {
  for (const n of names) assert.ok(picked.includes(n), `${n} in ${picked}`);
};

test("every guard exists", () => has(specs, ...GUARDS));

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
