// What passed, on which files: a test isn't run again until something it is about changes. Shared by
// every checkout, in the main one's node_modules/.cache/homy-passed (a file for each version of the
// code, the newest 50), used by `pnpm e2e:related` and `pnpm server:related`.
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { keyOf, mainCheckout } from "./server-binary.mjs";

const KEEP = 50;

/** The files that differ between two versions: added, changed or deleted. */
export function differing(before, now) {
  const paths = new Set([...Object.keys(before), ...Object.keys(now)]);
  return [...paths].filter((p) => before[p] !== now[p]).sort();
}

/**
 * `files` is the code as it is now, `{ path: hash }`. `picks(changed)` gives the Set of tests that
 * these changed files ask for, or null when it can't tell (then every one).
 */
export function passedTests(
  kind,
  files,
  { dir = join(mainCheckout(), "node_modules", ".cache", "homy-passed", kind) } = {},
) {
  const key = keyOf(files);
  const at = (k) => join(dir, `${k}.json`);
  const versions = () =>
    existsSync(dir)
      ? readdirSync(dir)
          .filter((f) => /^\w+\.json$/.test(f))
          .map((f) => f.slice(0, -5))
      : [];
  const read = (k) => {
    try {
      return JSON.parse(readFileSync(at(k), "utf8"));
    } catch {
      return { files: {}, passed: [] }; // removed meanwhile
    }
  };
  return {
    key,
    /** Those of `names` that passed on this very code. */
    same: (names) => {
      const { passed } = read(key);
      return names.filter((n) => passed.includes(n));
    },
    /** Those of `names` that passed on a version that differs only by files they aren't about. */
    still(names, picks) {
      const left = new Set(names);
      for (const k of versions()) {
        const { files: before, passed } = read(k);
        const mine = passed.filter((n) => left.has(n));
        if (mine.length === 0) continue;
        const changed = differing(before, files);
        const asked = changed.length === 0 ? new Set() : picks(changed);
        if (asked) for (const n of mine) if (!asked.has(n)) left.delete(n);
      }
      return names.filter((n) => !left.has(n));
    },
    add(names) {
      if (names.length === 0) return;
      mkdirSync(dir, { recursive: true });
      const passed = [...new Set([...read(key).passed, ...names])].sort();
      const part = join(dir, `.${key}-${process.pid}`);
      writeFileSync(part, JSON.stringify({ passed, files }));
      renameSync(part, at(key));
      const old = versions()
        .map((k) => ({ k, t: statSync(at(k), { throwIfNoEntry: false })?.mtimeMs ?? 0 }))
        .sort((a, b) => b.t - a.t)
        .slice(KEEP);
      for (const { k } of old) rmSync(at(k), { force: true });
    },
  };
}
