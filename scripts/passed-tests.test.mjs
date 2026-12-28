import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { passedIn } from "./e2e-related.mjs";
import { differing, passedTests } from "./passed-tests.mjs";

const hash = (n) => String(n).padStart(64, "0");
/** A file asks for the test of its name; `shared` can't be placed. */
const picks = (changed) => (changed.includes("shared") ? null : new Set(changed));

test("a pass stands until a file the test is about changes", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "homy-passed-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const at = (a, b, shared = 0) =>
    passedTests("x", { a: hash(a), b: hash(b), shared: hash(shared) }, { dir });
  const names = ["a", "b"];
  at(1, 1).add(names);
  assert.deepEqual(at(1, 1).still(names, picks), names);
  assert.deepEqual(at(2, 1).still(names, picks), ["b"], "a changed");
  assert.deepEqual(at(1, 1, 1).still(names, picks), [], "a change nobody can place");
  assert.deepEqual(at(2, 1).same(names), [], "not the very same code");
  // Back to what passed before: nothing to run.
  at(2, 1).add(["a"]);
  assert.deepEqual(at(1, 1).still(names, picks), names);
  // b passed long ago only: every change since counts, not just the last one.
  assert.deepEqual(at(2, 2).still(names, picks), ["a"]);
});

test("added and deleted files are changes", () => {
  assert.deepEqual(differing({ a: "1", b: "1" }, { b: "1", c: "1" }), ["a", "c"]);
});

test("in a run with failures, only the files whose every test passed count", () => {
  const spec = (name, ...tests) => ({
    specs: [{ file: `${name}.spec.ts`, tests }],
  });
  const ok = { status: "expected", expectedStatus: "passed" };
  const suites = [
    spec("good", ok, { status: "skipped", expectedStatus: "skipped" }),
    {
      suites: [
        spec("mixed", ok),
        spec("mixed", { status: "unexpected", expectedStatus: "passed" }),
      ],
    },
    spec("flaky", { status: "flaky", expectedStatus: "passed" }),
    spec("unreached", { status: "skipped", expectedStatus: "passed" }),
  ];
  const all = ["good", "mixed", "flaky", "unreached", "absent"];
  assert.deepEqual(passedIn({ suites, errors: [] }, all), ["good"]);
  assert.deepEqual(passedIn({ suites, errors: [{ message: "setup" }] }, all), []);
});
