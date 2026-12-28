import assert from "node:assert/strict";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { PLACES, problems, read, valid, write } from "./version.mjs";

const repo = path.resolve(import.meta.dirname, "..");

test("the repository has one version", () => {
  assert.deepEqual(problems(read(repo)), []);
});

test("a new version is written everywhere, and nothing else changes", () => {
  const root = mkdtempSync(path.join(tmpdir(), "homy-version-"));
  try {
    for (const [file] of PLACES) {
      mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      cpSync(path.join(repo, file), path.join(root, file));
    }
    const before = read(root)[0].version;
    write(root, "12.34.56");
    assert.ok(read(root).every((f) => f.version === "12.34.56"));
    assert.deepEqual(problems(read(root), "v12.34.56"), []);
    assert.equal(problems(read(root), "v12.34.5").length, 1);
    // Back again: only versions were touched.
    write(root, before);
    for (const [file] of PLACES)
      assert.equal(
        readFileSync(path.join(root, file), "utf8"),
        readFileSync(path.join(repo, file), "utf8"),
      );
    // One file left behind is named.
    const conf = path.join(root, "apps/homy/src-tauri/tauri.conf.json");
    writeFileSync(conf, readFileSync(conf, "utf8").replace(`"${before}"`, '"9.9.9"'));
    assert.match(problems(read(root)).join(), /tauri\.conf\.json has 9\.9\.9/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("only plain versions are accepted", () => {
  assert.ok(valid("1.20.3"));
  for (const v of ["1.2", "v1.2.3", "1.2.3-beta.1", "01.2.3", ""]) assert.ok(!valid(v), v);
});
