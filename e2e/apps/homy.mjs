// The Homy app as a household meets it: it opens, is given its server's address, signs in, shows
// Today, and is still signed in when it is opened again.
//   node e2e/apps/homy.mjs desktop <program>
//   node e2e/apps/homy.mjs ios <Homy.app> <simulator id>
//   node e2e/apps/homy.mjs android <apk>
// It needs a build with the `e2e` feature, and `homy-server` in HOMY_SERVER_BIN.
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { Page } from "./page.mjs";

const ID = "ch.homy.app";
const DRIVER = 4445;
const PORT = 18788;
const [kind, app, device] = process.argv.slice(2);
const run = (command, ...args) => execFileSync(command, args, { stdio: "inherit" });

const systems = {
  desktop: () => {
    // Its own settings, whatever Homy this computer has.
    const home = mkdtempSync(path.join(tmpdir(), "homy-app-home-"));
    let child;
    return {
      open() {
        const own = { HOME: home, XDG_DATA_HOME: home, XDG_CONFIG_HOME: home, LOCALAPPDATA: home };
        const env = { ...process.env, ...(process.platform === "darwin" ? {} : own) };
        child = spawn(app, [], { env, stdio: "inherit" });
      },
      close: () => child.kill(),
    };
  },
  ios: () => {
    const simctl = (...args) => run("xcrun", "simctl", ...args);
    execFileSync("xcrun", ["simctl", "bootstatus", device, "-b"], { stdio: "ignore" });
    simctl("install", device, app);
    return {
      open: () => simctl("launch", device, ID),
      close: () => simctl("terminate", device, ID),
      picture: (file) => simctl("io", device, "screenshot", file),
    };
  },
  android: () => {
    // With its permissions: Android 17 would ask over the page for the home network.
    run("adb", "install", "-r", "-g", app);
    // The emulator's own 127.0.0.1 leads here for the server, and ours there for the driver.
    run("adb", "reverse", `tcp:${PORT}`, `tcp:${PORT}`);
    run("adb", "forward", `tcp:${DRIVER}`, `tcp:${DRIVER}`);
    return {
      open: () => run("adb", "shell", "am", "start", "-W", "-n", `${ID}/.MainActivity`),
      close: () => run("adb", "shell", "am", "force-stop", ID),
      picture: (file) => writeFileSync(file, execFileSync("adb", ["exec-out", "screencap", "-p"])),
    };
  },
};

/** The server of this build, with one household. */
async function server() {
  const data = mkdtempSync(path.join(tmpdir(), "homy-app-server-"));
  const child = spawn(process.env.HOMY_SERVER_BIN, ["serve"], {
    cwd: data,
    env: {
      ...process.env,
      HOMY_CONFIG: "",
      DATABASE_URL: "",
      HOMY_DATA_DIR: data,
      HOMY_BIND: `127.0.0.1:${PORT}`,
      HOMY_DISCOVERY: "off",
      HOMY_MODEL_AUTO_DOWNLOAD: "off",
    },
    stdio: "ignore",
  });
  const url = `http://127.0.0.1:${PORT}`;
  for (let i = 0; ; i++) {
    if (child.exitCode !== null) throw new Error(`the server exited (${child.exitCode})`);
    if (
      await fetch(`${url}/api/health`).then(
        (r) => r.ok,
        () => false,
      )
    )
      break;
    if (i > 180) throw new Error("the server did not start");
    await sleep(1000);
  }
  const who = { email: "app@example.com", password: "correct horse battery" };
  const made = await fetch(`${url}/api/auth/register`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ ...who, name: "App", household_name: "App" }),
  });
  if (!made.ok) throw new Error(`register: ${made.status} ${await made.text()}`);
  return { child, who };
}

/** Whether the emulator shows buttons or a taskbar that take the bottom of the screen. */
function taskbar() {
  const windows = execFileSync("adb", ["shell", "dumpsys", "window"], { encoding: "utf8" });
  const bars = [
    ...windows.matchAll(/type=tappableElement.*?frame=\[\d+,(\d+)\]\[\d+,(\d+)\].*?visible=true/g),
  ];
  const shown = bars.some(([, top, bottom]) => Number(top) > 0 && Number(bottom) > Number(top));
  console.log(`bar at the bottom: ${shown}`);
  return shown;
}

const { child, who } = await server();
const page = new Page(DRIVER);
let system;
let failed = false;
try {
  system = systems[kind]();
  console.log("first start");
  system.open();
  await page.sees("Welcome to Homy", "heading", 120);
  await page.click("I have a Homy server");
  await page.fill("Address or pairing code", `127.0.0.1:${PORT}`);
  await page.click("Continue");
  await page.sees("Is this your Homy?");
  await page.click("Yes, connect");
  await page.fill("Email", who.email);
  await page.fill("Password", who.password);
  await page.click("Sign in");
  // A new household chooses its apps, then a phone offers its backup.
  await page.sees("Choose your apps", "heading", 60);
  await page.click("Continue");
  if (kind !== "desktop") {
    await page.sees("Back up this phone's photos?", "heading", 60);
    await page.click("Not now");
  }
  await page.sees("Good ", "heading", 60);
  // The page fills the screen: iOS once left a white band under it.
  const [inner, outer] = await page.evaluate("[innerHeight, screen.height]");
  if (kind === "ios" && inner !== outer) throw new Error(`page ${inner}, screen ${outer}`);
  // Android's taskbar, where it always shows, once covered the bottom of the page.
  if (kind === "android" && taskbar() && inner >= outer)
    throw new Error(`the taskbar covers the page: page ${inner}, screen ${outer}`);
  // What is kept is written a moment later.
  await sleep(2000);
  system.close();
  await sleep(2000);
  console.log("opened again");
  system.open();
  await page.sees("Good ", "heading", 120);
  console.log(`${kind}: ok`);
} catch (e) {
  failed = true;
  console.error(e);
}
system?.picture?.(path.resolve(`app-${kind}.png`));
system?.close();
child.kill();
process.exit(failed ? 1 : 0);
