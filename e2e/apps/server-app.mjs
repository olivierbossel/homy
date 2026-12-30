// Homy Server as a household installs it: it starts the server it holds on the folder and port of
// its settings, keeps the data across a restart and a crash, and leaves nothing running once it is gone.
//   node e2e/apps/server-app.mjs <bundle folder>
// Its first steps and window are tested in a browser (e2e/tests/server-app.spec.ts).
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { installed } from "./install.mjs";

const freePort = () =>
  new Promise((resolve) => {
    const s = createServer().listen(0, "127.0.0.1", () => {
      const { port } = s.address();
      s.close(() => resolve(port));
    });
  });
/** Waits until `is` gives something true. */
async function until(what, is, seconds) {
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await sleep(500)) {
    const got = await is();
    if (got) return got;
  }
  throw new Error(`${what}: not within ${seconds} s`);
}
const answers = (url) =>
  fetch(`${url}/api/health`)
    .then((r) => r.json())
    .catch(() => null);

for (const { kind, program } of installed(process.argv[2], "homy-server-app")) {
  // A space and an accent, as in the names of many people.
  const home = mkdtempSync(path.join(tmpdir(), "homy é "));
  const data = path.join(home, "data");
  mkdirSync(data);
  const port = await freePort();
  const url = `http://127.0.0.1:${port}`;
  const config = path.join(home, "homy.toml");
  writeFileSync(
    config,
    `data-dir = ${JSON.stringify(data)}\nport = ${port}\nlisten = "computer"\ndiscovery = "off"\n\n[env]\nHOMY_MODEL_AUTO_DOWNLOAD = "off"\n`,
  );
  const [command, ...first] =
    process.platform === "linux" ? ["dbus-run-session", "xvfb-run", "-a", program] : [program];
  const start = () =>
    spawn(command, [...first, "--hidden"], {
      env: { ...process.env, HOMY_CONFIG: config },
      stdio: "inherit",
      // Its own group: on Linux, the screen and the bus go with it.
      detached: process.platform !== "win32",
    });
  const died = path.join(data, "postgres/data/postmaster.pid");
  /** Killed, as when a computer runs out of memory: the server notices and stops cleanly. */
  const kill = async (app) => {
    if (process.platform === "win32") execFileSync("taskkill", ["/F", "/PID", String(app.pid)]);
    else execFileSync("pkill", ["-KILL", "-f", "homy-server-app"]);
    await until("the server stops with its app", async () => !(await answers(url)), 60);
    await until("Postgres stops with its app", () => !existsSync(died), 60);
  };
  /** Kills the server alone, as a crash would: the app starts it again, with its own Postgres. */
  const crash = async () => {
    const before = readFileSync(died, "utf8").split("\n")[0];
    if (process.platform === "win32") execFileSync("taskkill", ["/F", "/IM", "homy-server.exe"]);
    // Its name alone: `homy-server-app` is the app.
    else execFileSync("pkill", ["-KILL", "-f", "homy-server serve --managed"]);
    await until("the server is gone", async () => !(await answers(url)), 30);
    await until("the server starts again after a crash", () => answers(url), 120);
    const now = readFileSync(died, "utf8").split("\n")[0];
    if (now === before) throw new Error("the Postgres of the server that crashed is still used");
  };
  let app = start();
  try {
    const health = await until("the first start", () => answers(url), 180);
    if (health.app !== "homy" || !health.first_run) throw new Error(JSON.stringify(health));
    const made = await fetch(`${url}/api/auth/register`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({
        email: "app@example.com",
        name: "App",
        password: "correct horse battery",
        household_name: "App",
      }),
    });
    if (!made.ok) throw new Error(`register: ${made.status} ${await made.text()}`);
    await kill(app);
    app = start();
    const again = await until("the second start", () => answers(url), 120);
    if (again.first_run) throw new Error("the account is gone after a restart");
    await crash();
    if ((await answers(url))?.first_run) throw new Error("the account is gone after a crash");
    await kill(app);
    console.log(`${kind}: ok`);
  } catch (e) {
    const log = path.join(data, "postgres/log/postgres.log");
    if (existsSync(log)) console.error(readFileSync(log, "utf8").split("\n").slice(-40).join("\n"));
    throw e;
  }
}
process.exit(0);
