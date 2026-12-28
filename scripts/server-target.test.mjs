import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { isLibrary, seedTarget } from "./server-target.mjs";

test("Homy's own crates are never taken from another checkout", () => {
  assert.equal(isLibrary("homy-core"), false);
  assert.equal(isLibrary("homy-api-36e2d6330f020fed"), false);
  assert.equal(isLibrary("serde"), true);
});

test("a new checkout gets the libraries once, and never over a build of its own", {
  skip: !!process.env.CI || !!process.env.CARGO_TARGET_DIR || process.platform === "win32",
}, async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "homy-target-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const [donor, fresh] = [join(dir, "donor"), join(dir, "fresh")];
  const build = (c) => join(c, "server", "target", "debug", "build");
  for (const n of ["serde", "homy-core"]) {
    mkdirSync(join(build(donor), n), { recursive: true });
    writeFileSync(join(build(donor), n, "lib"), n);
  }
  mkdirSync(fresh);
  assert.equal(await seedTarget(fresh, [join(dir, "none")]), false);
  assert.equal(await seedTarget(fresh, [donor]), true);
  assert.deepEqual(readdirSync(build(fresh)), ["serde"]);
  assert.ok(existsSync(join(build(fresh), "serde", "lib")));
  assert.equal(await seedTarget(fresh, [donor]), false);
});
