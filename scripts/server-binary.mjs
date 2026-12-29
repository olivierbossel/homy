// The API's debug build, shared by every checkout: worktrees with the same `server/` run the same
// binary instead of compiling it again (about 10 minutes from scratch). Used by `pnpm server` and
// the e2e tests. Kept in the main checkout's node_modules/.cache/homy-server, the newest few.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  constants,
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  utimesSync,
} from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { declarations, declares } from "./uses.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const NAME = process.platform === "win32" ? "homy-server.exe" : "homy-server";
const KEEP = 5;

/** The main checkout, also from a worktree (which has no .env of its own). */
export function mainCheckout(root = ROOT) {
  try {
    const args = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    return dirname(execFileSync("git", args, { cwd: root }).toString().trim());
  } catch {
    return root;
  }
}

/** Whether a file can change the binary: the integration tests can't. */
export const inBinary = (path) => !/^server\/crates\/[^/]+\/tests\//.test(path);

/** Whether a file is compiled into the debug build: it reads the migrations from the checkout it runs in. */
export const compiled = (path) =>
  inBinary(path) && !/^server\/crates\/homy-db\/migrations\//.test(path);

/**
 * How cargo builds the API. With the whole workspace and `--examples` (there are none), the libraries
 * get the features that the tests give them: the server and the tests then share every library,
 * homy-core included, instead of compiling each twice.
 */
export const BUILD = ["build", "--workspace", "--bin", "homy-server", "--examples"];

/** The files git knows or would add under `paths`, as they are now: `{ path: hash }`, sorted. */
export function filesNow(root, paths, keep) {
  const args = ["ls-files", "-coz", "--exclude-standard", "--", ...paths];
  const listed = execFileSync("git", args, { cwd: root, maxBuffer: 1 << 26 }).toString();
  const files = {};
  for (const path of [...new Set(listed.split("\0"))].filter(Boolean).filter(keep).sort()) {
    const file = join(root, path);
    if (!existsSync(file)) continue; // deleted, not committed yet
    files[path] = createHash("sha256").update(readFileSync(file)).digest("hex");
  }
  return files;
}

/** The entry of a file's module declarations in a map of files (`withDeclarations`). */
export const DECLARED = "#modules";

/**
 * The same map, with the module declarations of each file in an entry of their own: two versions
 * that differ only by them then differ only by that entry, which asks for no test.
 */
export function withDeclarations(root, files) {
  const out = {};
  const hash = (text) => createHash("sha256").update(text).digest("hex");
  for (const [path, h] of Object.entries(files)) {
    out[path] = h;
    if (!declares(path)) continue;
    const { found, rest } = declarations(readFileSync(join(root, path), "utf8"));
    if (found.length === 0) continue;
    out[path] = hash(rest);
    out[`${path}${DECLARED}`] = hash(found.join("\n"));
  }
  return out;
}

/** One key for these files. */
export function keyOf(files, ...also) {
  const hash = createHash("sha256");
  for (const a of also) hash.update(a);
  for (const [path, h] of Object.entries(files))
    hash.update(`${path}\0`).update(Buffer.from(h, "hex"));
  return hash.digest("hex").slice(0, 20);
}

export const filesKey = (root, paths, keep, ...also) => keyOf(filesNow(root, paths, keep), ...also);

/** What the binary is made of: the compiler, its flags, and the files of `server/`. */
export const serverKey = (root = ROOT) =>
  filesKey(
    root,
    ["server"],
    compiled,
    execFileSync("rustc", ["-vV"], { cwd: join(root, "server") }),
    process.env.RUSTFLAGS ?? "",
  );

/** The path of the API built from this checkout, built first when no checkout has built it yet. */
export function serverBinary(root = ROOT) {
  const target = process.env.CARGO_TARGET_DIR ?? join(root, "server", "target");
  const built = join(target, "debug", NAME);
  const build = () => {
    const seed = join(ROOT, "scripts", "server-target.mjs");
    if (root === ROOT) execFileSync(process.execPath, [seed], { cwd: root, stdio: "inherit" });
    // In its turn (heavy.mjs), unless what called this already has a place.
    const queue = join(ROOT, "scripts", "heavy.mjs");
    const args = [...BUILD, "-q", "--manifest-path", join(root, "server", "Cargo.toml")];
    execFileSync(process.execPath, [queue, "cargo", ...args], { cwd: root, stdio: "inherit" });
  };
  if (process.env.CI) {
    build();
    return built;
  }
  const cache = join(mainCheckout(root), "node_modules", ".cache", "homy-server");
  const key = serverKey(root);
  const kept = join(cache, key, NAME);
  if (existsSync(kept)) {
    const now = new Date();
    utimesSync(join(cache, key), now, now);
    return kept;
  }
  console.log("Building the API (this version of server/ has no build yet)…");
  build();
  // Edited while it compiled: the build may be of either version, so nobody else gets it.
  if (serverKey(root) !== key) return built;
  const part = join(cache, `.${key}-${process.pid}`);
  mkdirSync(part, { recursive: true });
  copyFileSync(built, join(part, NAME), constants.COPYFILE_FICLONE);
  try {
    renameSync(part, join(cache, key));
  } catch {
    rmSync(part, { recursive: true, force: true }); // another checkout was first
  }
  const all = readdirSync(cache)
    .filter((d) => !d.startsWith("."))
    .map((d) => ({ d, at: statSync(join(cache, d)).mtimeMs }))
    .sort((a, b) => b.at - a.at);
  for (const { d } of all.slice(KEEP)) rmSync(join(cache, d), { recursive: true, force: true });
  return kept;
}
