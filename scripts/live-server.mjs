// `pnpm live`: the development data at a real address (HOMY_LIVE_URL), to try Homy from a phone away
// from home, with a real Telegram bot or an AI agent. The web app, the API, /mcp and /dav answer on
// one port. Nothing else starts it; see dev/README.md ("At a real address").
//
//   internet -> your reverse proxy (HTTPS) -> this computer's Caddy, :8788 -> the API, 127.0.0.1:8789
//
// It is `pnpm server` with what the internet asks for: other passwords than those in git, a secret of
// its own for the WhatsApp bridge, and the built web app, without the development tools.
import { execFileSync, spawn } from "node:child_process";
import { argon2Sync, randomBytes } from "node:crypto";
import { existsSync, rmSync, writeFileSync } from "node:fs";
import { createConnection } from "node:net";
import { networkInterfaces } from "node:os";
import { join } from "node:path";
import pg from "pg";

/** What Caddy opens to the network. */
export const PUBLIC_PORT = 8788;
/**
 * The API's own port. Never 8787, `pnpm server`'s: a Caddy site left behind by a crash would then
 * open that one, with its passwords from git.
 */
export const LIVE_API_PORT = 8789;
const MIN_PASSWORD = 10;
const CADDY = {
  bin: "/opt/homebrew/opt/caddy/bin/caddy",
  config: "/opt/homebrew/etc/Caddyfile",
  site: "/opt/homebrew/etc/caddy/sites/homy-live.caddy",
};

/** The address and the password from the environment, or an error that says what to write. */
export function liveSettings(env) {
  let url;
  try {
    url = new URL(env.HOMY_LIVE_URL ?? "");
  } catch {
    // Said below.
  }
  if (url?.protocol !== "https:" || url.pathname !== "/" || url.search || url.port)
    throw new Error(
      "Set HOMY_LIVE_URL in .env, for example HOMY_LIVE_URL=https://homy.example.org",
    );
  const password = env.HOMY_LIVE_PASSWORD ?? "";
  if (password.length < MIN_PASSWORD)
    throw new Error(
      `Set HOMY_LIVE_PASSWORD in .env (${MIN_PASSWORD} characters or more): the development ` +
        "accounts take it while Homy is open to the internet, since their own passwords are in git",
    );
  return { url: url.origin, host: url.hostname, password };
}

/** What the API gets on top of `pnpm server`'s environment. */
export const liveEnv = ({ url }, webDir) => ({
  HOMY_WEB_DIR: webDir,
  HOMY_PUBLIC_URL: url,
  HOMY_MIN_PASSWORD_LENGTH: String(MIN_PASSWORD),
});

export const caddySite = (
  host,
) => `# Homy at a real address. Written by \`pnpm live\` and removed when it stops.
http://${host}:${PUBLIC_PORT} {
	reverse_proxy 127.0.0.1:${LIVE_API_PORT} {
		# The proxy in front says https: keep it.
		trusted_proxies private_ranges
		flush_interval -1
	}
}
`;

/** A password as the server stores it (argon2id, the defaults of `hash_password` in homy-core). */
export function hashPassword(password) {
  const nonce = randomBytes(16);
  const [memory, passes, parallelism] = [19456, 2, 1];
  const tag = argon2Sync("argon2id", {
    message: password,
    nonce,
    memory,
    passes,
    parallelism,
    tagLength: 32,
  });
  const b64 = (b) => b.toString("base64").replace(/=+$/, "");
  return `$argon2id$v=19$m=${memory},t=${passes},p=${parallelism}$${b64(nonce)}$${b64(tag)}`;
}

/** Gives the accounts (email -> password) their passwords, all or none. */
async function setPasswords(connectionString, accounts) {
  const db = new pg.Client({ connectionString });
  await db.connect();
  try {
    await db.query("BEGIN");
    for (const [email, password] of accounts) {
      const { rowCount } = await db.query(
        "UPDATE users SET password_hash = $2 WHERE lower(email) = lower($1)",
        [email, hashPassword(password)],
      );
      if (rowCount === 0) throw new Error(`There is no ${email} in the development data`);
    }
    await db.query("COMMIT");
  } finally {
    await db.end();
  }
}

/** Whether something listens on a port of this computer. */
export const listening = (port) =>
  new Promise((resolve) => {
    const s = createConnection({ port, host: "127.0.0.1" });
    s.once("connect", () => {
      s.destroy();
      resolve(true);
    });
    s.once("error", () => resolve(false));
  });

/** Caddy reads its sites again. When one is wrong, it keeps the ones it has. */
const reloadCaddy = () =>
  execFileSync(CADDY.bin, ["reload", "--config", CADDY.config, "--adapter", "caddyfile"], {
    stdio: ["ignore", "ignore", "pipe"],
  });

function openSite(host) {
  writeFileSync(CADDY.site, caddySite(host));
  try {
    reloadCaddy();
  } catch (e) {
    rmSync(CADDY.site, { force: true });
    throw new Error(`Caddy refused the site: ${String(e.stderr ?? e.message).trim()}`);
  }
}

function closeSite() {
  if (!existsSync(CADDY.site)) return;
  rmSync(CADDY.site, { force: true });
  try {
    reloadCaddy();
  } catch {
    console.warn(`Caddy still has the site: run \`${CADDY.bin} reload --config ${CADDY.config}\`.`);
  }
}

const lanAddresses = () =>
  Object.values(networkInterfaces())
    .flat()
    .filter((i) => i.family === "IPv4" && !i.internal)
    .map((i) => i.address);

async function main() {
  // Read when dev/seed/config.ts loads, so before the imports below.
  process.env.DEV_API_PORT = String(LIVE_API_PORT);
  const config = await import("../dev/seed/config.ts");
  const { USERS } = await import("../dev/seed/users.ts");
  const { devDatabaseUrl, loadEnv, startDevServer } = await import("./dev-server.mjs");
  const { ROOT, DATASET } = config;

  if (DATASET !== "dev") throw new Error("`pnpm live` serves the development data only");
  const env = loadEnv();
  const live = liveSettings(env);
  if (!existsSync(CADDY.bin) || !existsSync(CADDY.config))
    throw new Error(`Caddy isn't installed (${CADDY.bin}, ${CADDY.config})`);
  for (const port of [
    LIVE_API_PORT,
    PUBLIC_PORT,
    config.FAKES_PORT,
    config.IMAP_PORT,
    config.SMTP_PORT,
  ])
    if (await listening(port))
      throw new Error(
        `Port ${port} is in use. \`pnpm server\` and \`pnpm live\` share their data: stop the other one first`,
      );

  const database = devDatabaseUrl(env).toString();
  const accounts = Object.values(USERS);
  const protect = () =>
    setPasswords(
      database,
      accounts.map((u) => [u.email, live.password]),
    );
  const unprotect = () =>
    setPasswords(
      database,
      accounts.map((u) => [u.email, u.password]),
    );

  let stopping = false;
  let web;
  let server;
  async function stop(code) {
    if (stopping) return;
    stopping = true;
    console.log("\nClosing…");
    closeSite();
    web?.kill("SIGTERM");
    if (server) {
      await server.child.stop();
      await unprotect().catch((e) => {
        console.error(`The accounts keep the live password: ${e.message}`);
      });
      server.child.kill("SIGTERM"); // Already stopped: this only forgets its pid file.
    }
    process.exit(code);
  }
  for (const sig of ["SIGINT", "SIGTERM", "SIGHUP"])
    process.on(sig, () => void stop(process.exitCode ?? 0));

  // In a folder of its own: `apps/homy/dist` is cleaned and built by others.
  const webDir = join(ROOT, "node_modules/.cache/homy-live-web");
  rmSync(webDir, { recursive: true, force: true });
  const { VITE_HOMY_SERVER: _, ...webEnv } = process.env; // the web app's server is its own address
  console.log("Building the web app…");
  web = spawn(
    process.execPath,
    [
      "node_modules/vite/bin/vite.js",
      ...["build", "--watch", "--emptyOutDir", "--outDir", webDir, "--logLevel", "error"],
    ],
    { cwd: join(ROOT, "apps/homy"), env: webEnv, stdio: ["ignore", "inherit", "inherit"] },
  );
  web.on("exit", () => {
    if (stopping) return;
    console.error("The web app's build stopped.");
    void stop(1);
  });
  while (!existsSync(join(webDir, "index.html"))) await new Promise((r) => setTimeout(r, 200));

  await protect();
  server = startDevServer({
    extraEnv: liveEnv(live, webDir),
    beforeStart: protect,
    afterStop: unprotect,
    bridgeSecret: randomBytes(32).toString("hex"),
    telegram: { api: "https://api.telegram.org", simulated: config.BOT_TOKEN },
  });
  server.child.on("exit", (code) => {
    if (!stopping) console.error(`The API stopped (${code}).`);
    void stop(code ?? 1);
  });
  while (
    !(await fetch(`${config.API_URL}/api/health`).then(
      (r) => r.ok,
      () => false,
    ))
  ) {
    if (stopping) return;
    await new Promise((r) => setTimeout(r, 200));
  }
  if (stopping) return;
  openSite(live.host);

  console.log(
    `\nHomy is open to the network, for ${live.url}\n` +
      `  Your reverse proxy forwards to  ${lanAddresses()
        .map((a) => `http://${a}:${PUBLIC_PORT}`)
        .join("  or  ")}\n` +
      `  Accounts                        those of dev/README.md, with HOMY_LIVE_PASSWORD\n` +
      "  A change to the web app shows after a reload.\n" +
      "  Enter: rebuild and restart the API.  Ctrl-C: close.\n",
  );

  // In another process: the fakes, and Telegram through them, keep answering while it compiles.
  const build = () =>
    new Promise((resolve, reject) => {
      const p = spawn(
        process.execPath,
        [
          "--input-type=module",
          "-e",
          `const { serverBinary } = await import(${JSON.stringify(new URL("./server-binary.mjs", import.meta.url).href)});
           try { console.log("\\n" + serverBinary()); }
           catch { process.exit(1); } // cargo said why`,
        ],
        { cwd: ROOT, stdio: ["ignore", "pipe", "inherit"] },
      );
      let out = "";
      p.stdout.on("data", (c) => {
        out += c;
      });
      p.on("exit", (code) =>
        code === 0
          ? resolve(out.trim().split("\n").at(-1))
          : reject(new Error("it doesn't compile")),
      );
    });
  let building = false;
  process.stdin.on("data", async () => {
    if (building || stopping) return;
    building = true;
    try {
      console.log("Building the API…");
      const binary = await build();
      if (stopping) return;
      if (server.snapshots.busy) throw new Error("the data is being copied, try again");
      await server.swap(binary);
      console.log("The API runs the new build.");
    } catch (e) {
      if (!stopping) console.error(`The API wasn't replaced: ${e.message}`);
    } finally {
      building = false;
    }
  });
}

if (import.meta.url === `file://${process.argv[1]}`)
  main().catch((e) => {
    console.error(e.message);
    // Once something is open, through the signal's way out, which closes it.
    process.exitCode = 1;
    if (process.listenerCount("SIGTERM") > 0) process.kill(process.pid, "SIGTERM");
    else process.exit();
  });
