import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

const module = new URL("./heavy.mjs", import.meta.url).href;
const env = { ...process.env, CI: "", HOMY_HEAVY_HELD: "" };
const code = (dir, places, body) =>
  `import { heavy } from ${JSON.stringify(module)}; import { appendFileSync } from "node:fs";
   const options = ${JSON.stringify({ dir, places, every: 10 })}; const free = await heavy(options); ${body}`;
const args = (c) => ["--input-type=module", "-e", c];
const folder = (t) => {
  const dir = mkdtempSync(join(tmpdir(), "homy-heavy-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
};

test("never more at once than there are places, and all get their turn", async (t) => {
  const dir = folder(t);
  const log = join(dir, "log");
  const work = `appendFileSync(${JSON.stringify(log)}, "+"); await new Promise((r) => setTimeout(r, 60)); appendFileSync(${JSON.stringify(log)}, "-"); free();`;
  const codes = await Promise.all(
    Array.from(
      { length: 8 },
      () =>
        new Promise((r) =>
          spawn(process.execPath, args(code(join(dir, "places"), 2, work)), { env }).on("exit", r),
        ),
    ),
  );
  assert.deepEqual(codes, Array(8).fill(0));
  let now = 0;
  let most = 0;
  for (const c of readFileSync(log, "utf8")) {
    now += c === "+" ? 1 : -1;
    most = Math.max(most, now);
  }
  assert.equal(now, 0);
  assert.equal(most, 2);
  assert.deepEqual(readdirSync(join(dir, "places")), []);
});

test("the place of a process that was killed is free again; nested work doesn't wait", (t) => {
  const dir = folder(t);
  const { pid } = spawnSync(process.execPath, ["-e", ""]);
  writeFileSync(join(dir, "0"), String(pid));
  const r = spawnSync(process.execPath, args(code(dir, 1, "await heavy(options); free();")), {
    env,
    timeout: 10_000,
  });
  assert.equal(r.status, 0, String(r.stderr));
  assert.deepEqual(readdirSync(dir), []);
});
