import assert from "node:assert/strict";
import { test } from "node:test";
import { createSnapshots, snapshotDatabase } from "./dev-snapshots.mjs";

test("a snapshot's database is named after the dev database", () => {
  assert.equal(snapshotDatabase("homy_dev", "before_move"), "homy_dev_snap_before_move");
});

test("names can't reach another database or folder", () => {
  for (const bad of [
    "",
    "../data",
    'x"; DROP DATABASE homy',
    "A",
    "a-b",
    "_x",
    "a".repeat(31),
    null,
  ])
    assert.throws(() => snapshotDatabase("homy_dev", bad), /name/);
});

test("only the dev database is snapshotted", () => {
  const at = (db) => () => createSnapshots({ url: new URL(`postgres://localhost/${db}`) });
  assert.throws(at("homy"), /refusing/);
  assert.throws(at("homy_e2e"), /refusing/);
  assert.doesNotThrow(at("homy_dev"));
});
