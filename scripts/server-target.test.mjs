import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  realpathSync,
  rmSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { isLibrary, seedTarget } from "./server-target.mjs";
import { staleIncremental, staleUnits } from "./stale-builds.mjs";

const noCargo = spawnSync("cargo", ["--version"]).status !== 0;
const off =
  noCargo || !!process.env.CI || !!process.env.CARGO_TARGET_DIR || process.platform === "win32";

test("Homy's own crates are told from the libraries", () => {
  assert.equal(isLibrary("homy-core"), false);
  assert.equal(isLibrary("homy-api-36e2d6330f020fed"), false);
  assert.equal(isLibrary("serde"), true);
});

const write = (root, path, text) => {
  mkdirSync(join(root, path, ".."), { recursive: true });
  writeFileSync(join(root, path), text);
};
const lib = (n) => `pub fn n() -> u32 { ${n} }\n`;

/** A checkout of three crates: the binary prints what the two libraries return, and its path. */
function checkout(root) {
  write(root, "server/Cargo.toml", '[workspace]\nresolver = "3"\nmembers = ["crates/*"]\n');
  const crate = (name, deps = "") =>
    write(
      root,
      `server/crates/${name}/Cargo.toml`,
      `[package]\nname = "${name}"\nversion = "0.1.0"\nedition = "2024"\n[dependencies]\n${deps}`,
    );
  crate("homy-a");
  crate("homy-b");
  crate("homy-app", 'homy-a = { path = "../homy-a" }\nhomy-b = { path = "../homy-b" }\n');
  write(root, "server/crates/homy-a/src/lib.rs", lib(1));
  write(root, "server/crates/homy-b/src/lib.rs", lib(1));
  write(
    root,
    "server/crates/homy-app/src/main.rs",
    'fn main() { println!("{} {} {}", homy_a::n(), homy_b::n(), env!("CARGO_MANIFEST_DIR")); }\n',
  );
}

function build(root) {
  const r = spawnSync(
    "cargo",
    ["build", "-v", "--offline", "--manifest-path", join(root, "server/Cargo.toml")],
    { encoding: "utf8" },
  );
  assert.equal(r.status, 0, r.stderr);
  const [a, b, dir] = execFileSync(join(root, "server/target/debug/homy-app"))
    .toString()
    .trim()
    .split(" ");
  return { a, b, dir, fresh: [...r.stderr.matchAll(/Fresh (\S+)/g)].map((m) => m[1]).sort() };
}

test("a new checkout builds only the crates that differ, whatever the dates say", {
  skip: off,
}, async (t) => {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "homy-target-")));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const [donor, fresh] = [join(dir, "donor"), join(dir, "fresh")];
  checkout(donor);
  build(donor);
  checkout(fresh);
  // Another version of a crate, older than the donor's build: cargo alone would take it for built.
  const other = "server/crates/homy-b/src/lib.rs";
  write(fresh, other, lib(2));
  utimesSync(join(fresh, other), new Date(0), new Date(0));

  assert.equal(await seedTarget(fresh, [join(dir, "none")]), false);
  assert.equal(await seedTarget(fresh, [donor]), true);
  const r = build(fresh);
  assert.deepEqual([r.a, r.b], ["1", "2"]);
  assert.deepEqual(r.fresh, ["homy-a"]);
  assert.ok(r.dir.startsWith(fresh), "the path of its own checkout");
  assert.equal(await seedTarget(fresh, [donor]), false, "never over a build of its own");
  assert.equal(build(donor).b, "1", "the donor is untouched");

  // An edit after that is seen as usual.
  write(fresh, "server/crates/homy-a/src/lib.rs", lib(3));
  assert.equal(build(fresh).a, "3");
});

test("the closest checkout gives its build", { skip: off }, async (t) => {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "homy-target-")));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const [far, near, fresh] = ["far", "near", "fresh"].map((n) => join(dir, n));
  for (const c of [far, near, fresh]) checkout(c);
  write(far, "server/crates/homy-a/src/lib.rs", lib(9));
  for (const c of [far, near])
    write(c, `server/target/debug/build/homy-${c === far ? "far" : "near"}/unit/x`, "");
  assert.equal(await seedTarget(fresh, [far, near]), true);
  assert.deepEqual(readdirSync(join(fresh, "server/target/debug/build")), ["homy-near"]);
});

test("every library comes from the same checkout: those of two do not fit together", {
  skip: off,
}, async (t) => {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "homy-target-")));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const [far, near, fresh] = ["far", "near", "fresh"].map((n) => join(dir, n));
  for (const c of [far, near, fresh]) checkout(c);
  write(far, "server/crates/homy-a/src/lib.rs", lib(9));
  const built = (c, unit) => write(c, `server/target/debug/build/${unit}/x`, c);
  for (const u of ["serde/one", "homy-a/near"]) built(near, u);
  for (const u of ["serde/one", "serde/two", "image/one", "homy-a/far"]) built(far, u);
  assert.equal(await seedTarget(fresh, [far, near]), true);
  const at = (n) => readdirSync(join(fresh, "server/target/debug/build", n)).sort();
  assert.deepEqual(readdirSync(join(fresh, "server/target/debug/build")).sort(), [
    "homy-a",
    "serde",
  ]);
  assert.deepEqual(at("serde"), ["one"]);
  assert.deepEqual(at("homy-a"), ["near"]);
});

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
