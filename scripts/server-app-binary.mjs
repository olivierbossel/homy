#!/usr/bin/env node
// Puts `homy-server` where the Homy Server app takes it from (`externalBin` in its tauri.conf.json):
//   node scripts/server-app-binary.mjs [path to homy-server] [--target <triple>]
// The default is this checkout's release build, for this computer.
import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, mkdirSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const at = args.indexOf("--target");
const target =
  at >= 0
    ? args.splice(at, 2)[1]
    : execFileSync("rustc", ["-vV"], { encoding: "utf8" }).match(/^host: (.+)$/m)?.[1];
if (!target) throw new Error("for which computer? Say it with --target");
const exe = target.includes("windows") ? ".exe" : "";
const from = path.resolve(args[0] ?? path.join(root, `server/target/release/homy-server${exe}`));
if (!existsSync(from)) {
  console.error(`${from} is not there: build the server first (docs/self-hosting.md)`);
  process.exit(1);
}
const to = path.join(root, "apps/server/src-tauri/binaries", `homy-server-${target}${exe}`);
mkdirSync(path.dirname(to), { recursive: true });
copyFileSync(from, to);
chmodSync(to, 0o755);
console.log(path.relative(root, to));
