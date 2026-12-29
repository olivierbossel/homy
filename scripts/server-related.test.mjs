import assert from "node:assert/strict";
import { test } from "node:test";
import { areas, failedAreas, programs, relatedServer, tablesIn } from "./server-related.mjs";

const its = areas();
const core = "server/crates/homy-core/src";
const pick = (...files) => {
  const r = relatedServer(files, its);
  assert.equal(r.all, null, `runs everything for ${r.all}`);
  return [...r.tests.keys()];
};
const has = (picked, ...names) => {
  for (const n of names) assert.ok(picked.includes(n), `${n} in ${picked}`);
};

test("an app's code asks for its crate and its areas, not the others'", () => {
  const p = pick(`${core}/apps/shopping/mod.rs`);
  assert.deepEqual(p.sort(), ["homy-core", "shopping"]);
  has(pick(`${core}/apps/photos/albums.rs`), "albums", "photos");
  has(pick("server/crates/homy-api/src/routes/apps/chores.rs"), "homy-api", "chores", "openapi");
});

test("an area runs itself; the app and documents run nothing", () => {
  assert.deepEqual(pick("server/crates/homy-api/tests/it/voice.rs"), ["voice"]);
  assert.deepEqual(pick("apps/homy/src/main.tsx", "server/README.md"), []);
});

test("what every test stands on runs everything", () => {
  for (const f of [
    "server/Cargo.lock",
    "server/crates/homy-core/Cargo.toml",
    "server/crates/homy-core/src/lib.rs",
    "server/crates/homy-core/src/error.rs",
    "server/crates/homy-db/migrations/0999_xyz.sql",
    "server/crates/homy-api/tests/it/common/mod.rs",
    "server/crates/homy-new/src/lib.rs",
  ])
    assert.equal(relatedServer([f], its).all, f);
});

test("a migration asks for the areas in its name, upgrades and exports", () => {
  const p = pick("server/crates/homy-db/migrations/0175_default_calendar_colors.sql");
  has(p, "homy-db", "upgrades", "portability", "calendar", "calendars");
  assert.ok(!p.includes("shopping"));
});

test("a migration named after no area asks for those of its tables", () => {
  const sql = "-- all TABLE x\nALTER TABLE calendars ADD a int;\nUPDATE address_books SET a = 1;";
  assert.deepEqual(tablesIn(sql), ["calendars", "address_books"]);
  const file = "server/crates/homy-db/migrations/0999_xyz.sql";
  const r = relatedServer([file], its, undefined, undefined, () => tablesIn(sql));
  assert.equal(r.all, null);
  has([...r.tests.keys()], "calendars", "contact_books", "upgrades");
  assert.ok(!r.tests.has("shopping"));
});

test("a shared module asks for the tests of what uses it", () => {
  const by = (users) => relatedServer([`${core}/xyz.rs`], its, undefined, () => users);
  const r = by([`${core}/apps/shopping/mod.rs`]);
  assert.equal(r.all, null);
  assert.deepEqual([...r.tests.keys()].sort(), ["homy-core", "shopping"]);
  assert.match(r.tests.get("shopping"), /xyz\.rs → .*shopping/);
  assert.equal(by(null).all, `${core}/xyz.rs`, "everybody uses it");
  assert.ok(by([`${core}/error.rs`]).all, "modules that only use each other");
});

test("module declarations alone, and another crate's tests", () => {
  assert.deepEqual(pick(`${core}/lib.rs#modules`), []);
  assert.deepEqual(pick("server/crates/homy-jobs/tests/queue.rs"), ["homy-jobs"]);
});

test("the test programs are read from cargo's messages", () => {
  const m = (name, executable, test = true) =>
    JSON.stringify({
      reason: "compiler-artifact",
      manifest_path: "/x/crates/homy-api/Cargo.toml",
      target: { name },
      profile: { test },
      executable,
    });
  const out = [m("it", "/t/it"), m("homy-server", "/t/bin", false), m("lib", null), "text"];
  assert.deepEqual(programs(out.join("\n")), [
    { crate: "homy-api", target: "it", path: "/t/it", dir: "/x/crates/homy-api" },
  ]);
});

test("a shared fixture asks for the tests that name it", () => {
  const p = pick("e2e/fixtures/models/catalog.json");
  has(p, "voice", "photo_insights", "homy-models");
  assert.ok(!p.includes("shopping"));
});

test("failed areas are read from cargo's output", () => {
  const out = "test ai::reads ... ok\ntest inbox::sends_mail ... FAILED\n\ntest result: FAILED.";
  assert.deepEqual([...failedAreas(out)], ["inbox"]);
});
