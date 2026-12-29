import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { expect, timing } from "./runs.mjs";

const MINUTE = 60_000;

test("a run's time is split, and the next one expects the same", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "homy-runs-"));
  t.after(() => rmSync(dir, { recursive: true }));
  const file = join(dir, "runs.json");
  let clock = 0;
  const run = () => timing("x", 4, { file, now: () => clock });
  const first = run();
  clock += MINUTE;
  first.done("compiled");
  clock += MINUTE;
  first.done("tested");
  first.end();
  if (!process.env.CI) assert.equal(run().expected, 120);
});

test("fewer tests are expected to take less, more to take more", () => {
  const runs = [{ size: 10, seconds: 100 }];
  assert.ok(expect(runs, 2) < 100 && expect(runs, 20) > 100);
  assert.ok(expect([], 1) < expect([], 30));
});
