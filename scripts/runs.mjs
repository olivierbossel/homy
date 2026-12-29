// How long test runs take, and how the last full one went. Shared by every checkout, in the main
// one's node_modules/.cache: the queue (heavy.mjs) lets the shortest run go first.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { mainCheckout } from "./server-binary.mjs";

const cache = (...path) => join(mainCheckout(), "node_modules", ".cache", ...path);
const read = (file) => {
  try {
    return JSON.parse(readFileSync(file, "utf8"));
  } catch {
    return null;
  }
};

/** Seconds of a run that nothing is known about yet: some to start, and some for each test file. */
const GUESS = { start: 60, each: 15 };

/** What earlier runs of a kind say of one with `size` test files, in seconds (without waiting). */
export function expect(runs = [], size = 1) {
  if (runs.length === 0) return GUESS.start + GUESS.each * size;
  // The one closest in size, in proportion.
  const near = runs.reduce((a, b) => (Math.abs(b.size - size) <= Math.abs(a.size - size) ? b : a));
  return Math.round(near.seconds * (0.5 + (0.5 * size) / near.size));
}

const minutes = (ms) => {
  const s = Math.round(ms / 1000);
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${s % 60} s`;
};

/** Splits the time of a run: `done(part)` after each part, then `end()` prints it and keeps it. */
export function timing(kind, size, { file = cache("homy-runs.json"), now = Date.now } = {}) {
  const parts = new Map();
  let at = now();
  return {
    expected: expect(read(file)?.[kind], size),
    done(part) {
      const t = now();
      parts.set(part, (parts.get(part) ?? 0) + t - at);
      at = t;
    },
    end(keep = true) {
      const line = [...parts].map(([p, ms]) => `${p} ${minutes(ms)}`).join(", ");
      console.log(`Time: ${line}.`);
      if (!keep || process.env.CI) return;
      const worked = [...parts].reduce((n, [p, ms]) => (p === "waited" ? n : n + ms), 0);
      const all = read(file) ?? {};
      const runs = [...(all[kind] ?? []), { size, seconds: Math.round(worked / 1000) }].slice(-20);
      mkdirSync(dirname(file), { recursive: true });
      writeFileSync(`${file}.${process.pid}`, JSON.stringify({ ...all, [kind]: runs }));
      renameSync(`${file}.${process.pid}`, file);
    },
  };
}

const DAY = 86_400_000;
/** The last run of everything on `main` (`forklift full`): `{ commit, ok, failed, at }`. */
function lastFullRun() {
  const args = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
  try {
    const git = execFileSync("git", args, { cwd: mainCheckout() }).toString().trim();
    return read(join(git, "forklift", "lanes", "full.json"))?.result;
  } catch {
    return null; // not a git checkout
  }
}

/** A line when the last full run failed, is missing or is over two days old. */
export function fullRunWarning(last = lastFullRun(), now = Date.now()) {
  if (process.env.CI) return null;
  const days = last ? Math.floor((now - last.at) / DAY) : 0;
  const state = !last
    ? "has never run (forklift full)"
    : !last.ok
      ? `failed on ${last.commit.slice(0, 7)} (${last.failed}, forklift status)`
      : days >= 2
        ? `is ${days} days old (forklift full)`
        : null;
  return state && `Careful: the full suite ${state}. It catches what this choice of tests misses.`;
}
