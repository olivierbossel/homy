// Builds and test runs of every checkout take turns, in the queue of `forklift` (forklift.json). Where it
// isn't installed (a contributor's computer, CI) they run at once.
//   node scripts/queue.mjs cargo test …   runs a command in its turn
import { spawn, spawnSync } from "node:child_process";

const free = () =>
  !!process.env.CI ||
  !!process.env.FORKLIFT_HELD ||
  spawnSync("forklift", ["help"], { stdio: "ignore" }).status !== 0;

/** Runs `[command, ...args]` when there is a place for it; returns its exit code. */
export function queued(words, { name, expected, cwd } = {}) {
  const flags = [name && `--name=${name}`, expected && `--expected=${expected}`].filter(Boolean);
  const [command, ...args] = free() ? words : ["forklift", "queue", ...flags, "--", ...words];
  return new Promise((resolve) => {
    const child = spawn(command, args, { cwd, stdio: "inherit" });
    for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, () => child.kill(sig));
    child.on("error", (e) => {
      console.error(e.message);
      resolve(127);
    });
    child.on("exit", (code) => resolve(code ?? 1));
  });
}

/**
 * For a script: true when it has its place and can go on. Otherwise it runs again in its turn, and
 * only its exit code is left to give.
 */
export async function inTurn(options) {
  if (free()) return true;
  process.exitCode = await queued([process.execPath, ...process.argv.slice(1)], options);
  return false;
}

if (import.meta.url === `file://${process.argv[1]}`)
  process.exitCode = await queued(process.argv.slice(2));
