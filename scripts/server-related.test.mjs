import assert from "node:assert/strict";
import { test } from "node:test";
import { areas, failedAreas, relatedServer } from "./server-related.mjs";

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

test("a shared fixture asks for the tests that name it", () => {
  const p = pick("e2e/fixtures/models/catalog.json");
  has(p, "voice", "photo_insights", "homy-models");
  assert.ok(!p.includes("shopping"));
});

test("failed areas are read from cargo's output", () => {
  const out = "test ai::reads ... ok\ntest inbox::sends_mail ... FAILED\n\ntest result: FAILED.";
  assert.deepEqual([...failedAreas(out)], ["inbox"]);
});
