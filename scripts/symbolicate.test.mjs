import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { symbolicate } from "./symbolicate.mjs";

test("a frame becomes its place in the source, and one without a map stays", () => {
  const dir = mkdtempSync(join(tmpdir(), "homy-maps-"));
  try {
    mkdirSync(join(dir, "assets"));
    // Column 10 of the built line 1 is line 3, column 5 of the source.
    const map = { version: 3, sources: ["../../src/lib/a.ts"], names: [], mappings: "SAEI" };
    writeFileSync(join(dir, "assets", "index-a1.js.map"), JSON.stringify(map));
    assert.equal(
      symbolicate('["at f (/assets/index-a1.js:1:12)","at /assets/other.js:1:2"]', dir),
      '["at f (src/lib/a.ts:3:5)","at /assets/other.js:1:2"]',
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
