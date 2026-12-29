// `pnpm server:check`: all that a batch of changes in `server/` needs before a commit, in one turn of
// the queue: format, lint, the TypeScript client, then the related tests. Stops at the first that
// fails, the quickest first. What follows goes to the tests (`pnpm server:check photos`).
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { changedFiles } from "./e2e-related.mjs";
import { heavy } from "./heavy.mjs";
import { timing } from "./runs.mjs";
import { seedTarget } from "./server-target.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const manifest = ["--manifest-path", "server/Cargo.toml"];
const names = process.argv.slice(2);

/** The steps, in order: `[name, command, arguments]`. */
export const steps = (tests = []) => [
  ["format", "cargo", ["fmt", ...manifest, "--all", "--check"]],
  ["lint", "cargo", ["clippy", ...manifest, "--all-targets", "--", "-D", "warnings"]],
  ["client", process.execPath, ["scripts/gen-api.mjs"]],
  ["tests", process.execPath, ["scripts/server-related.mjs", ...tests]],
];

async function main() {
  if (names.length === 0 && !changedFiles().some((f) => f.startsWith("server/")))
    return console.log("This branch changes nothing in server/.");
  const time = timing("server check", 1);
  const free = await heavy({ expected: time.expected });
  time.done("waited");
  await seedTarget();
  let status = 0;
  for (const [name, command, args] of steps(names)) {
    console.log(`\n${name}`);
    const r = spawnSync(command, args, { cwd: ROOT, stdio: "inherit" });
    if (r.error) console.error(r.error.message);
    time.done(name);
    status = r.status ?? 1;
    if (status !== 0) {
      console.error(`\nFailed: ${name}. What comes after it did not run.`);
      break;
    }
  }
  free();
  time.end(status === 0);
  process.exitCode = status;
}

if (import.meta.url === `file://${process.argv[1]}`) await main();
