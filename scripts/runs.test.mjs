import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { expect, fullRunDue, fullRunWarning, timing } from "./runs.mjs";

const MINUTE = 60_000;

test("a run's time is split, and the next one expects the same without the waiting", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "homy-runs-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "runs.json");
  let clock = 0;
  const run = () => timing("x", 4, { file, now: () => clock });
  const first = run();
  clock += 9 * MINUTE;
  first.done("waited");
  clock += 2 * MINUTE;
  first.done("tested");
  first.end();
  if (!process.env.CI) assert.equal(run().expected, 120);
});

test("fewer tests are expected to take less, more to take more", () => {
  const runs = [{ size: 10, seconds: 100 }];
  assert.ok(expect(runs, 2) < 100 && expect(runs, 20) > 100);
  assert.ok(expect([], 1) < expect([], 30));
});

test("a full run that failed, is old or is missing is told", { skip: !!process.env.CI }, () => {
  const now = Date.parse("2026-01-10T00:00:00Z");
  const at = (day, passed = true) => ({
    at: `2026-01-${day}T00:00:00Z`,
    commit: "abcdef0123",
    passed,
    failed: passed ? [] : ["x"],
  });
  assert.equal(fullRunWarning(at("09"), now), null);
  assert.match(fullRunWarning(at("09", false), now), /failed on abcdef0/);
  assert.match(fullRunWarning(at("05"), now), /5 days old/);
  assert.match(fullRunWarning(null, now), /never run/);
});

test("the full run is due each day, and as soon as main moves after a failure", () => {
  const now = Date.parse("2026-01-10T12:00:00Z");
  const last = { at: "2026-01-10T02:00:00Z", commit: "a", passed: true };
  assert.equal(fullRunDue(null, "a", now), true);
  assert.equal(fullRunDue(last, "b", now), false, "less than a day");
  assert.equal(fullRunDue({ ...last, at: "2026-01-09T02:00:00Z" }, "b", now), true);
  assert.equal(fullRunDue({ ...last, passed: false }, "b", now), true, "the fix may be there");
  assert.equal(fullRunDue({ ...last, passed: false }, "a", now), false, "the same code");
});
