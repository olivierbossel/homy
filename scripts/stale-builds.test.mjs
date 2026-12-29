import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readdirSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { staleIncremental, staleUnits, worksIn } from "./stale-builds.mjs";

const write = (root, path, text) => {
  mkdirSync(join(root, path, ".."), { recursive: true });
  writeFileSync(join(root, path), text);
};

test("only the newest builds of each of Homy's targets is kept", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "homy-stale-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const unit = (crate, hash, kind, features, at) => {
    const u = join(dir, crate, hash);
    write(
      u,
      `fingerprint/${kind}.json`,
      JSON.stringify({ features, target: 1, profile: 1, path: 1 }),
    );
    write(u, "fingerprint/invoked.timestamp", "");
    utimesSync(join(u, "fingerprint/invoked.timestamp"), at, at);
  };
  unit("homy-core", "old", "lib-homy_core", "[]", 1);
  for (const [i, u] of ["build", "test", "workspace"].entries())
    unit("homy-core", u, "lib-homy_core", "[]", 2 + i);
  unit("homy-core", "feature", "lib-homy_core", '["x"]', 1);
  unit("homy-core", "tests", "test-lib-homy_core", "[]", 1);
  unit("serde", "old", "lib-serde", "[]", 1);
  unit("serde", "new", "lib-serde", "[]", 2);
  for (const p of staleUnits(dir)) rmSync(p, { recursive: true });
  assert.deepEqual(readdirSync(join(dir, "homy-core")).sort(), [
    "build",
    "feature",
    "test",
    "tests",
    "workspace",
  ]);
  assert.equal(readdirSync(join(dir, "serde")).length, 2);
  assert.deepEqual(staleUnits(join(dir, "none")), []);
});

test("the newest incremental caches of each crate are kept", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "homy-incremental-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  for (const [i, name] of ["homy_core-a", "homy_core-b", "homy_core-c", "homy_db-a"].entries()) {
    mkdirSync(join(dir, name));
    utimesSync(join(dir, name), i + 1, i + 1);
  }
  assert.deepEqual(staleIncremental(dir, 2), [join(dir, "homy_core-a")]);
  assert.deepEqual(staleIncremental(join(dir, "none")), []);
});

test("a program counts in the folder that it works in, and only there", () => {
  const lsof = "p12\nfcwd\nn/homy/landing/e2e\np13\nfcwd\nn/homy\n";
  assert.equal(worksIn(lsof, "/homy/landing/e2e"), true);
  assert.equal(worksIn(lsof, "/homy/landing"), true);
  assert.equal(worksIn(lsof, "/homy/lane-1/e2e"), false);
  assert.equal(worksIn(lsof, "/homy/land"), false);
});
