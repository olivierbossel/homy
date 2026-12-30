import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { passedIn, specsIn } from "./e2e-related.mjs";
import { differing, passedTests } from "./passed-tests.mjs";
import { areasIn } from "./server-related.mjs";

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
  // Back to what passed before: nothing to run.
  at(2, 1).add(["a"]);
  assert.deepEqual(at(1, 1).still(names, picks), names);
  // b passed long ago only: every change since counts, not just the last one.
  assert.deepEqual(at(2, 2).still(names, picks), ["a"]);
});

test("a whole run after the repair of a test does that one again, not the others", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "homy-passed-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const at = (inbox, app = 0) =>
    passedTests(
      "x",
      {
        "apps/homy/src/app.tsx": hash(app),
        "e2e/tests/inbox.spec.ts": hash(inbox),
        "e2e/tests/todo.spec.ts": hash(0),
      },
      { dir },
    );
  const names = ["inbox", "todo"];
  at(1).add(["todo"]); // inbox failed
  assert.deepEqual(at(1).still(names, specsIn), ["todo"], "the same code");
  assert.deepEqual(at(2).still(names, specsIn), ["todo"], "inbox repaired");
  assert.deepEqual(at(2, 1).still(names, specsIn), [], "the app changed: everything");
  assert.equal(specsIn(["e2e/tests/helpers.ts"]), null, "shared by every test");
});

test("server areas that use the repaired one are done again too", () => {
  const it = (a) => `server/crates/homy-api/tests/it/${a}.rs`;
  const code = {
    oauth: "use crate::common;",
    mcp: "use crate::oauth::{agent, call};",
    logs: "use crate::{common, mcp::rpc};",
    todo: "// oauth, only in words",
  };
  assert.deepEqual([...(areasIn([it("oauth")], code) ?? [])], ["oauth", "mcp", "logs"]);
  assert.deepEqual([...(areasIn([it("todo")], code) ?? [])], ["todo"]);
  assert.equal(areasIn([it("common/mod")], code), null);
  assert.equal(areasIn([it("main")], code), null);
  assert.equal(areasIn([it("todo"), "server/crates/homy-core/src/auth.rs"], code), null);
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
