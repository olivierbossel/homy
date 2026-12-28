// Heavy work (Rust builds, test runs) of every checkout takes turns: past a few at once they
// only slow each other down, until tests time out and fail for nothing. A place is a file that
// holds the process's number, in the main checkout's node_modules/.cache/homy-heavy; the place of
// a process that is gone is free. `HOMY_HEAVY` sets how many places (default 2, 0 for no limit).
//   node scripts/heavy.mjs cargo test …   runs a command when there is a place
import { spawn } from "node:child_process";
import {
  linkSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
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

/**
 * Waits for a place, and returns what gives it back. What it starts runs in the same place
 * (`HOMY_HEAVY_HELD`), so a test run that needs a build never waits for itself.
 */
export async function heavy({
  dir = join(mainCheckout(), "node_modules", ".cache", "homy-heavy"),
  places = Number(process.env.HOMY_HEAVY ?? 2),
  every = 500,
} = {}) {
  if (process.env.CI || process.env.HOMY_HEAVY_HELD || !(places > 0)) return () => {};
  mkdirSync(dir, { recursive: true });
  for (let told = false; ; ) {
    for (let i = 0; i < places; i++) {
      const place = join(dir, String(i));
      if (!take(place)) continue;
      process.env.HOMY_HEAVY_HELD = "1";
      const free = () => {
        process.off("exit", free);
        delete process.env.HOMY_HEAVY_HELD;
        rmSync(place, { force: true });
      };
      process.on("exit", free);
      return free;
    }
    if (!told) console.log(`Waiting: ${places} builds or test runs are under way (HOMY_HEAVY).`);
    told = true;
    await new Promise((r) => setTimeout(r, every));
  }
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [command, ...args] = process.argv.slice(2);
  await heavy();
  const child = spawn(command, args, { stdio: "inherit" });
  for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, () => child.kill(sig));
  child.on("error", (e) => {
    console.error(e.message);
    process.exit(127);
  });
  child.on("exit", (status) => process.exit(status ?? 1));
}
