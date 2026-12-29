// Heavy work (Rust builds, test runs) of every checkout takes turns: past a few at once they
// only slow each other down, until tests time out and fail for nothing. A place is a file that
// holds the process's number, in the main checkout's node_modules/.cache/homy-heavy; the place of
// a process that is gone is free. `HOMY_HEAVY` sets how many places (default 2, 0 for no limit); only
// one is given while the computer lacks memory. The shortest job waiting goes first, unless one has
// waited ten minutes: each leaves a file `wait-<process>` with when it came and how long it expects.
// With `HOMY_HEAVY_LAST=1` a job lets every other one go first, however long it has waited.
// Cargo gets its share of the processors: all of them divided by the places (`CARGO_BUILD_JOBS`).
//   node scripts/heavy.mjs cargo test …   runs a command when there is a place
import { execFileSync, spawn } from "node:child_process";
import {
  linkSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { availableParallelism } from "node:os";
import { join } from "node:path";
import { timing } from "./runs.mjs";
import { mainCheckout } from "./server-binary.mjs";

const alive = (pid) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch (e) {
    return e.code === "EPERM";
  }
};

/** Takes the place if it is free or its holder is gone. */
function take(place) {
  // Linked in one step, number included: nobody sees a place that is taken but still empty.
  const mine = `${place}.${process.pid}`;
  writeFileSync(mine, String(process.pid));
  try {
    linkSync(mine, place);
    return true;
  } catch (e) {
    if (e.code !== "EEXIST") throw e;
  } finally {
    rmSync(mine, { force: true });
  }
  try {
    const { ino } = statSync(place);
    if (alive(Number(readFileSync(place, "utf8")))) return false;
    // Two may find the same holder gone: only what was looked at is put aside.
    const gone = `${place}.gone-${process.pid}`;
    renameSync(place, gone);
    if (statSync(gone).ino !== ino) {
      try {
        linkSync(gone, place); // another process had just taken it: give it back
      } catch {}
    }
    rmSync(gone, { force: true });
  } catch (e) {
    if (e.code !== "ENOENT") throw e;
  }
  return false; // tried again at the next turn
}

const PATIENCE = 10 * 60_000;

/**
 * Who goes next: the one that waited longest past the limit, otherwise the shortest job. Those
 * marked `last` only go when nobody else waits.
 */
export function next(all, now = Date.now(), patience = PATIENCE) {
  const normal = all.filter((w) => !w.last);
  const waiting = normal.length > 0 ? normal : all;
  const late = waiting.filter((w) => now - w.at >= patience);
  const first = (list, by) => list.reduce((a, b) => (by(b, a) < 0 ? b : a));
  const older = (a, b) => a.at - b.at || a.pid - b.pid;
  if (late.length > 0) return first(late, older);
  return first(waiting, (a, b) => a.expected - b.expected || older(a, b));
}

/** Those that wait; the files of processes that are gone are removed. */
function line(dir) {
  const out = [];
  for (const f of readdirSync(dir)) {
    const pid = Number(f.match(/^wait-(\d+)$/)?.[1]);
    if (!pid) continue;
    try {
      if (alive(pid)) out.push({ pid, ...JSON.parse(readFileSync(join(dir, f), "utf8")) });
      else rmSync(join(dir, f), { force: true });
    } catch {} // it just got its place
  }
  return out;
}

/** Whether macOS says that memory is short. */
function pressed() {
  if (process.platform !== "darwin") return false;
  try {
    const level = execFileSync("sysctl", ["-n", "kern.memorystatus_vm_pressure_level"]);
    return Number(level) >= 2;
  } catch {
    return false;
  }
}

/** The processors a build may use, so that a build in every place fills the computer just once. */
export const share = (places, cores = availableParallelism()) =>
  Math.max(2, Math.floor(cores / places));

/** What holds the places, and since when. */
function holders(dir, places) {
  const out = [];
  for (let i = 0; i < places; i++)
    try {
      const place = join(dir, String(i));
      const args = ["-o", "command=", "-p", readFileSync(place, "utf8")];
      const command = execFileSync("ps", args).toString().trim().slice(0, 90);
      const since = Math.round((Date.now() - statSync(place).mtimeMs) / 60_000);
      out.push(`  for ${since} min: ${command}`);
    } catch {} // free meanwhile
  return out.join("\n");
}

/**
 * Waits for a place, and returns what gives it back. What it starts runs in the same place
 * (`HOMY_HEAVY_HELD`), so a test run that needs a build never waits for itself.
 */
export async function heavy({
  dir = join(mainCheckout(), "node_modules", ".cache", "homy-heavy"),
  places = Number(process.env.HOMY_HEAVY ?? 2),
  every = 500,
  expected = 300, // seconds
  patience = PATIENCE,
  short = pressed,
  last = process.env.HOMY_HEAVY_LAST === "1",
} = {}) {
  if (process.env.CI || process.env.HOMY_HEAVY_HELD || !(places > 0)) return () => {};
  mkdirSync(dir, { recursive: true });
  const ticket = join(dir, `wait-${process.pid}`);
  const leave = () => rmSync(ticket, { force: true });
  writeFileSync(`${ticket}.new`, JSON.stringify({ at: Date.now(), expected, last }));
  renameSync(`${ticket}.new`, ticket);
  process.on("exit", leave);
  for (let told = false; ; ) {
    const mine = next(line(dir), Date.now(), patience).pid === process.pid;
    const given = mine && places > 1 && short() ? 1 : places;
    for (let i = 0; mine && i < given; i++) {
      const place = join(dir, String(i));
      if (!take(place)) continue;
      process.off("exit", leave);
      leave();
      process.env.HOMY_HEAVY_HELD = "1";
      const own = !process.env.CARGO_BUILD_JOBS;
      if (own) process.env.CARGO_BUILD_JOBS = String(share(places));
      const free = () => {
        process.off("exit", free);
        delete process.env.HOMY_HEAVY_HELD;
        if (own) delete process.env.CARGO_BUILD_JOBS;
        rmSync(place, { force: true });
      };
      process.on("exit", free);
      return free;
    }
    if (!told)
      console.log(
        `Waiting: ${places} builds or test runs are under way (HOMY_HEAVY).\n${holders(dir, places)}`,
      );
    told = true;
    await new Promise((r) => setTimeout(r, every));
  }
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [command, ...args] = process.argv.slice(2);
  const time = timing(`heavy ${[command, ...args].slice(0, 2).join(" ")}`, 1);
  await heavy({ expected: time.expected });
  time.done("waited");
  const child = spawn(command, args, { stdio: "inherit" });
  for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, () => child.kill(sig));
  child.on("error", (e) => {
    console.error(e.message);
    process.exit(127);
  });
  child.on("exit", (status) => {
    time.done("worked");
    time.end(status === 0);
    process.exit(status ?? 1);
  });
}
