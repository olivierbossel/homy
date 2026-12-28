// Before cargo runs in a new worktree: starts its `server/target` with what another checkout
// compiled, the libraries (some 600 crates) and Homy's own crates, so that only the crates that
// differ, and those that use them, are left to build. The files are clones: on macOS (APFS) and
// Linux (btrfs, XFS) they take no disk space until they change.
// Each checkout keeps its own target: with a shared one, cargo would make the sessions wait in line.
//
// Cargo compares dates, not contents, to decide what is up to date. So after the copy:
//   - a source file with the same content as the donor's gets the donor's date: as up to date here
//     as it is there, never more;
//   - any other file is dated now, whatever its date was: what uses it is built again;
//   - what holds the path of its checkout (`env!("CARGO_MANIFEST_DIR")`) isn't copied.
import { execFile, execFileSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  utimesSync,
} from "node:fs";
import { cpus } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const run = promisify(execFile);

/** Whether a folder of target/debug/build is an outside library's, or one of Homy's crates. */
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

/** The files under `server/`, build outputs left out. */
function sources(root) {
  const out = [];
  const walk = (dir) => {
    if (!existsSync(join(root, dir))) return;
    for (const e of readdirSync(join(root, dir), { withFileTypes: true })) {
      const path = `${dir}/${e.name}`;
      if (e.isDirectory()) {
        if (path !== "server/target") walk(path);
      } else if (e.isFile()) out.push(path);
    }
  };
  walk("server");
  return out;
}

const sameContent = (a, b) => {
  if (!existsSync(a) || !existsSync(b) || statSync(a).size !== statSync(b).size) return false;
  return readFileSync(a).equals(readFileSync(b));
};

/** Dates the sources of `root` for a target copied from `donor` (see the top). */
export function alignDates(root, donor) {
  const same = new Set();
  const now = new Date();
  const files = sources(root);
  for (const f of files) {
    const [ours, theirs] = [join(root, f), join(donor, f)];
    // The date is read after the content: an edit in between only makes the file look newer.
    const at = sameContent(ours, theirs) ? statSync(theirs).mtime : now;
    utimesSync(ours, at, at);
    if (at !== now) same.add(f);
  }
  // Build scripts watch folders too (migrations): the same way, deepest first.
  const dirs = new Set(
    files.flatMap((f) => {
      const parts = f.split("/");
      return parts.slice(2).map((_, i) => parts.slice(0, i + 2).join("/"));
    }),
  );
  for (const d of [...dirs].sort((a, b) => b.length - a.length)) {
    const [ours, theirs] = [join(root, d), join(donor, d)];
    const names = readdirSync(ours).sort();
    const equal =
      existsSync(theirs) &&
      names.join("/") === readdirSync(theirs).sort().join("/") &&
      names.every((n) => same.has(`${d}/${n}`));
    const at = equal ? statSync(theirs).mtime : now;
    utimesSync(ours, at, at);
    if (equal) same.add(d);
  }
  return { same: files.filter((f) => same.has(f)).length, files: files.length };
}

/** Removes from a copied build folder of Homy's what holds the path of the donor's checkout. */
function dropPathDependent(dir) {
  const units = [dir, ...readdirSync(dir).map((n) => join(dir, n))].filter((d) =>
    statSync(d).isDirectory(),
  );
  for (const unit of units) {
    if (!existsSync(unit)) continue;
    const holds = [unit, join(unit, "out")]
      .filter((d) => existsSync(d) && statSync(d).isDirectory())
      .flatMap((d) => readdirSync(d).map((n) => join(d, n)))
      .some((f) => f.endsWith(".d") && readFileSync(f, "utf8").includes("CARGO_MANIFEST_DIR"));
    if (holds) rmSync(unit, { recursive: true, force: true });
  }
}

/** The checkouts with a finished build, the one whose `server/` is the closest to ours first. */
function donors(root, from) {
  const files = sources(root);
  return from
    .map((c) => ({ c, build: join(c, "server", "target", "debug", "build") }))
    .filter(({ build }) => existsSync(build) && !building(dirname(build)))
    .map(({ c, build }) => ({
      c,
      same: files.filter((f) => sameContent(join(root, f), join(c, f))).length,
      // As close: the one that built more (its tests too).
      units: readdirSync(build)
        .filter((n) => !isLibrary(n))
        .reduce((n, d) => n + readdirSync(join(build, d)).length, 0),
    }))
    .sort((a, b) => b.same - a.same || b.units - a.units)
    .map(({ c }) => c);
}

/**
 * The libraries of `from` that `to` doesn't have, `[source, folder]`. A library is built once for
 * each set of features (the tests ask for others than the server), each in a folder of its own.
 */
function missing(from, to) {
  const out = [];
  for (const name of readdirSync(from).filter(isLibrary)) {
    if (!existsSync(join(to, name))) out.push([join(from, name), to]);
    else if (!/-[0-9a-f]{16}$/.test(name))
      for (const unit of readdirSync(join(from, name)))
        if (!existsSync(join(to, name, unit))) out.push([join(from, name, unit), join(to, name)]);
  }
  return out;
}

/** Clones `[source, folder]` pairs, a few at a time. */
async function clone(pairs) {
  const flags = process.platform === "darwin" ? ["-cRp"] : ["-Rp", "--reflink=auto"];
  const byFolder = new Map();
  for (const [source, folder] of pairs)
    byFolder.set(folder, [...(byFolder.get(folder) ?? []), source]);
  const batches = [];
  for (const [folder, all] of byFolder)
    while (all.length > 0) batches.push([...flags, ...all.splice(0, 10), folder]);
  const next = async () => {
    for (let b = batches.pop(); b; b = batches.pop()) await run("cp", b);
  };
  await Promise.all(Array.from({ length: Math.min(8, cpus().length) }, next));
}

export async function seedTarget(root = ROOT, from = checkouts(root)) {
  if (process.env.CI || process.env.CARGO_TARGET_DIR || process.platform === "win32") return false;
  const debug = join(root, "server", "target", "debug");
  if (existsSync(join(debug, "build"))) return false;
  const [donor, ...others] = donors(root, from);
  if (!donor) return false;
  const donorDebug = join(donor, "server", "target", "debug");
  const start = Date.now();
  const part = join(root, "server", "target", `.seed-${process.pid}`);
  mkdirSync(part, { recursive: true });
  const names = readdirSync(join(donorDebug, "build"));
  let dated;
  try {
    await clone(names.map((n) => [join(donorDebug, "build", n), part]));
    for (const n of names) if (!isLibrary(n)) dropPathDependent(join(part, n));
    dated = alignDates(root, donor);
    // A build that started meanwhile may have changed what was being copied.
    if (building(donorDebug)) return false;
    for (const other of others) {
      const theirs = join(other, "server", "target", "debug");
      const pairs = missing(join(theirs, "build"), part);
      await clone(pairs);
      if (building(theirs))
        // half-written ones may be among them
        for (const [source, folder] of pairs)
          rmSync(join(folder, basename(source)), { recursive: true, force: true });
    }
    mkdirSync(debug, { recursive: true });
    renameSync(part, join(debug, "build"));
  } catch (e) {
    // Only a head start: cargo compiles what isn't there.
    console.warn(`Could not reuse the build of ${donor}: ${e.message.split("\n")[0]}`);
    return false;
  } finally {
    rmSync(part, { recursive: true, force: true });
  }
  const s = Math.round((Date.now() - start) / 1000);
  console.log(
    `Build reused from ${donor} in ${s} s (${dated.files - dated.same} of ${dated.files} files of server/ differ).`,
  );
  return true;
}

if (import.meta.url === `file://${process.argv[1]}`) await seedTarget();
