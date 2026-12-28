// Installs what a household downloads, as it would, and gives the program to start.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { installers } from "../../scripts/collect-bundles.mjs";

const run = (command, ...args) => execFileSync(command, args, { stdio: "inherit" });

/** The first file under `dir` that `is` accepts. */
function find(dir, is) {
  for (const e of readdirSync(dir, { withFileTypes: true, recursive: true })) {
    const file = path.join(e.parentPath, e.name);
    if (e.isFile() && is(e.name, file)) return file;
  }
  throw new Error(`nothing to start in ${dir}`);
}

/** Each installer of `bundle` for this system, installed: `{ kind, program }`. */
export function* installed(bundle, name) {
  const root = mkdtempSync(path.join(tmpdir(), "homy-app-"));
  const found = installers(bundle);
  if (!found.length) throw new Error(`no installer in ${bundle}`);
  for (const { kind, file } of found) {
    console.log(`installing ${file}`);
    if (kind === "deb") {
      run("sudo", "apt-get", "install", "-y", path.resolve(file));
      const listed = execFileSync("dpkg-deb", ["-c", file], { encoding: "utf8" });
      const program = listed.match(new RegExp(`[ /](usr/bin/${name})$`, "m"))?.[1];
      if (!program) throw new Error(`${name} is not in ${file}`);
      yield { kind, program: `/${program}` };
    } else if (kind === "appimage") {
      const program = path.join(root, "app.AppImage");
      cpSync(file, program);
      run("chmod", "+x", program);
      // No FUSE on the machines of GitHub: it unpacks itself to run.
      process.env.APPIMAGE_EXTRACT_AND_RUN = "1";
      yield { kind, program };
    } else if (kind === "dmg") {
      const at = path.join(root, "dmg");
      mkdirSync(at);
      run("hdiutil", "attach", "-nobrowse", "-readonly", "-mountpoint", at, file);
      const app = readdirSync(at).find((f) => f.endsWith(".app"));
      const to = path.join(root, app);
      run("cp", "-R", path.join(at, app), to);
      run("hdiutil", "detach", at);
      yield { kind, program: path.join(to, "Contents/MacOS", name) };
    } else if (kind === "nsis") {
      const to = path.join(root, "app");
      // `/D` comes last, without quotes.
      execFileSync(file, ["/S", `/D=${to}`], { stdio: "inherit", windowsVerbatimArguments: true });
      yield { kind, program: find(to, (f) => f.toLowerCase() === `${name}.exe`) };
    }
  }
}
