// Before cargo runs in a new worktree: starts its `server/target` with the libraries another
// checkout compiled (some 600 crates), so that only Homy's own crates are left to build. The files
// are clones: on macOS (APFS) and Linux (btrfs, XFS) they take no disk space until they change.
// Each checkout keeps its own target: with a shared one, cargo would make the sessions wait in line.
import { execFile, execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, renameSync, rmSync } from "node:fs";
import { cpus } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const run = promisify(execFile);

/** Whether a folder of target/debug/build is an outside library's: Homy's depend on the checkout. */
export const isLibrary = (name) => !/^homy(-|$)/.test(name);

function checkouts(root) {
  const args = ["worktree", "list", "--porcelain"];
  return execFileSync("git", args, { cwd: root })
    .toString()
    .split("\n")
    .filter((l) => l.startsWith("worktree "))
    .map((l) => l.slice("worktree ".length))
    .filter((p) => p !== root);
}

/** Cargo keeps its lock open while it builds: half-written files must not be copied. */
function building(debug) {
  const locks = [".cargo-lock", ".cargo-build-lock"].map((f) => join(debug, f)).filter(existsSync);
  if (locks.length === 0) return false;
  try {
    return (
      execFileSync("lsof", ["-t", ...locks])
        .toString()
        .trim() !== ""
    );
  } catch (e) {
    return String(e.stdout ?? "").trim() !== ""; // lsof exits 1 when nobody has one of them open
  }
}

export async function seedTarget(root = ROOT, from = checkouts(root)) {
  if (process.env.CI || process.env.CARGO_TARGET_DIR || process.platform === "win32") return false;
  const debug = join(root, "server", "target", "debug");
  if (existsSync(join(debug, "build"))) return false;
  const donor = from
    .map((c) => join(c, "server", "target", "debug"))
    .find((d) => existsSync(join(d, "build")) && !building(d));
  if (!donor) return false;
  const start = Date.now();
  const part = join(root, "server", "target", `.seed-${process.pid}`);
  mkdirSync(part, { recursive: true });
  const flags = process.platform === "darwin" ? ["-cRp"] : ["-Rp", "--reflink=auto"];
  const names = readdirSync(join(donor, "build")).filter(isLibrary);
  try {
    const next = async () => {
      for (let batch = names.splice(0, 10); batch.length > 0; batch = names.splice(0, 10))
        await run("cp", [...flags, ...batch.map((n) => join(donor, "build", n)), part]);
    };
    await Promise.all(Array.from({ length: Math.min(8, cpus().length) }, next));
    // A build that started meanwhile may have changed what was being copied.
    if (building(donor)) return false;
    mkdirSync(debug, { recursive: true });
    renameSync(part, join(debug, "build"));
  } catch (e) {
    // Only a head start: cargo compiles what isn't there.
    console.warn(`Could not reuse the libraries of ${donor}: ${e.message.split("\n")[0]}`);
    return false;
  } finally {
    rmSync(part, { recursive: true, force: true });
  }
  console.log(`Libraries reused from ${donor} in ${Math.round((Date.now() - start) / 1000)} s.`);
  return true;
}

if (import.meta.url === `file://${process.argv[1]}`) await seedTarget();
