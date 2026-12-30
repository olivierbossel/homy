#!/usr/bin/env node
// The list that installed Homy Servers read to find a new version (apps/server/src-tauri/src/updater.rs):
//   node scripts/update-feed.mjs <version> <folder of the release> > server-app.json
// Made from the signatures (`.sig`) that the build wrote beside its update files. Without any, it writes
// nothing and exits with 3: the release was built without the update key (docs/releasing.md).
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const DOWNLOADS = "https://github.com/olivierbossel/homy/releases/download";
/** The updater's name for each system, and the file it replaces the app with. */
const SYSTEMS = {
  "darwin-aarch64": "aarch64-apple-darwin.app.tar.gz",
  "linux-x86_64": "x86_64-unknown-linux-gnu.AppImage",
  "linux-aarch64": "aarch64-unknown-linux-gnu.AppImage",
  "windows-x86_64": "x86_64-pc-windows-msvc.exe",
};

/** `signatures`: what each `.sig` holds, by the name of the file it signs. `null` when there are none. */
export function feed(version, signatures, date = new Date()) {
  const files = Object.entries(SYSTEMS).map(([system, end]) => [
    system,
    `homy-server-app-${version}-${end}`,
  ]);
  const missing = files.filter(([, file]) => !signatures[file]).map(([, file]) => file);
  if (missing.length === files.length) return null;
  // Some without the others: their owners would never hear of it.
  if (missing.length) throw new Error(`not signed: ${missing.join(", ")}`);
  const platforms = Object.fromEntries(
    files.map(([system, file]) => [
      system,
      { signature: signatures[file].trim(), url: `${DOWNLOADS}/v${version}/${file}` },
    ]),
  );
  return { version, pub_date: date.toISOString(), platforms };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [version, folder] = process.argv.slice(2);
  const signatures = Object.fromEntries(
    readdirSync(folder)
      .filter((f) => f.endsWith(".sig"))
      .map((f) => [f.slice(0, -4), readFileSync(path.join(folder, f), "utf8")]),
  );
  const made = feed(version, signatures);
  if (!made) process.exit(3);
  console.log(JSON.stringify(made, null, 2));
}
