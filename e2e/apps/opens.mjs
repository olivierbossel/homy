// The shipped Homy app, installed from each of its installers: it opens and stays open.
//   node e2e/apps/opens.mjs <bundle folder> <program>
// What it does is tested on the same code with the tests' way in (homy.mjs).
import { spawn } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";
import { installed } from "./install.mjs";

for (const { kind, program } of installed(process.argv[2], process.argv[3])) {
  const [command, ...args] =
    process.platform === "linux" ? ["dbus-run-session", "xvfb-run", "-a", program] : [program];
  const app = spawn(command, args, { stdio: "inherit", detached: process.platform !== "win32" });
  let failed;
  app.on("error", (e) => {
    failed = e;
  });
  await sleep(15_000);
  if (failed) throw failed;
  if (app.exitCode !== null) throw new Error(`${kind}: it closed by itself (${app.exitCode})`);
  // With what it started: the screen and the bus on Linux.
  if (process.platform === "win32") app.kill();
  else process.kill(-app.pid, "SIGTERM");
  await sleep(2000);
  console.log(`${kind}: ok`);
}
process.exit(0);
