// Starts a Homy API for end-to-end tests on its own database (`homy_e2e`), created if missing.
// Reads DATABASE_URL from the repository's .env, like `pnpm server`.
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import { createServer as createTcpServer } from "node:net";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const env = { ...process.env };
const envFile = join(root, ".env");
if (existsSync(envFile)) {
  for (const line of readFileSync(envFile, "utf8").split("\n")) {
    const m = line.match(/^\s*([A-Z_][A-Z0-9_]*)\s*=\s*(.*)\s*$/);
    if (m && env[m[1]] === undefined) env[m[1]] = m[2].replace(/^["']|["']$/g, "");
  }
}
if (!env.DATABASE_URL && !process.env.E2E_DATABASE_URL)
  throw new Error("DATABASE_URL is not set (see .env.example)");
// CI passes its own database; locally we create `homy_e2e` in the compose Postgres.
const own = process.env.E2E_DATABASE_URL;
const url = new URL(own ?? env.DATABASE_URL);
const db = "homy_e2e";
if (!own) url.pathname = `/${db}`;

if (!own)
  try {
    execFileSync(
      "docker",
      [
        "compose",
        "exec",
        "-T",
        "db",
        "psql",
        "-U",
        url.username,
        "-d",
        "postgres",
        "-tc",
        `SELECT 1 FROM pg_database WHERE datname = '${db}'`,
      ],
      { cwd: root, stdio: ["ignore", "pipe", "inherit"] },
    )
      .toString()
      .trim() === "1" ||
      execFileSync(
        "docker",
        [
          "compose",
          "exec",
          "-T",
          "db",
          "psql",
          "-U",
          url.username,
          "-d",
          "postgres",
          "-c",
          `CREATE DATABASE ${db}`,
        ],
        { cwd: root, stdio: "inherit" },
      );
  } catch (e) {
    console.error("Could not create the e2e database. Is `docker compose up -d db` running?");
    throw e;
  }

// A fake Telegram Bot API, so tests can link chats and read what the bot sends:
// POST /e2e/updates {token, update} queues an update; GET /e2e/sent?chat_id= lists messages.
// Tokens containing "bad" are refused, like a wrong token.
const telegramPort = Number(process.env.E2E_TELEGRAM_PORT ?? "8791");
const queued = new Map(); // token -> updates
const sent = [];
// The fake WhatsApp bridge: linked households and what it sent.
const BRIDGE_SECRET = "e2e-bridge-secret-0123456789";
const bridgeLinked = new Set();
const bridgeSent = [];
const bridgeCodes = new Set();
// Files a bot can download: file_id -> bytes, served at /file/bot<token>/photos/<file_id>.jpg.
const files = new Map();
const readJson = (req) =>
  new Promise((resolve) => {
    let body = "";
    req.on("data", (c) => {
      body += c;
    });
    req.on("end", () => resolve(body ? JSON.parse(body) : {}));
  });
createServer(async (req, res) => {
  const reply = (status, value) => {
    res.writeHead(status, { "content-type": "application/json" });
    res.end(JSON.stringify(value));
  };
  const url = new URL(req.url ?? "/", "http://fake");
  if (url.pathname === "/e2e/files") {
    const { file_id, base64 } = await readJson(req);
    files.set(file_id, Buffer.from(base64, "base64"));
    return reply(200, { ok: true });
  }
  const file = url.pathname.match(/^\/file\/bot[^/]+\/photos\/(.+)\.jpg$/);
  if (file) {
    const bytes = files.get(file[1]);
    if (!bytes) return reply(404, { ok: false, description: "Not Found" });
    res.writeHead(200, { "content-type": "image/jpeg" });
    return res.end(bytes);
  }
  if (url.pathname === "/e2e/updates") {
    const { token, update } = await readJson(req);
    queued.set(token, [...(queued.get(token) ?? []), update]);
    return reply(200, { ok: true });
  }
  if (url.pathname === "/e2e/imap/deliver") {
    const { user, raw, date } = await readJson(req);
    const box = mailboxes.get(user) ?? [];
    box.push({
      uid: box.length + 1,
      raw: Buffer.from(raw, "utf8"),
      date: date ?? new Date().toISOString(),
    });
    mailboxes.set(user, box);
    return reply(200, { uid: box.length });
  }
  if (url.pathname === "/e2e/mail") {
    const to = url.searchParams.get("to");
    return reply(
      200,
      outbox.filter((m) => !to || m.to.includes(to)),
    );
  }
  if (url.pathname === "/e2e/sent") {
    const chat = url.searchParams.get("chat_id");
    return reply(
      200,
      sent.filter((m) => !chat || String(m.chat_id) === chat),
    );
  }
  // A fake WhatsApp bridge (integrations/whatsapp-bridge) under /bridge: pairing shows a QR code
  // until POST /e2e/bridge/link {household} "scans" it; sent messages: GET /e2e/bridge/sent.
  if (url.pathname === "/e2e/bridge/link") {
    const { household } = await readJson(req);
    bridgeLinked.add(household);
    return reply(200, { ok: true });
  }
  if (url.pathname === "/e2e/bridge/sent") return reply(200, bridgeSent);
  const session = url.pathname.match(/^\/bridge\/sessions\/([0-9a-f-]+)(\/send)?$/);
  if (session) {
    if (req.headers.authorization !== `Bearer ${BRIDGE_SECRET}`)
      return reply(401, { error: "unauthorized" });
    const [, household, send] = session;
    if (send) {
      bridgeSent.push({ household, ...(await readJson(req)) });
      res.writeHead(204);
      return res.end();
    }
    if (req.method === "DELETE") {
      bridgeLinked.delete(household);
      res.writeHead(204);
      return res.end();
    }
    const body = req.method === "POST" ? await readJson(req) : {};
    if (bridgeLinked.has(household))
      return reply(200, { state: "connected", number: "41790001122", name: "Homy Family" });
    // Like the real bridge, the pairing code stays in the session until the phone is linked.
    if (body.phone) bridgeCodes.add(household);
    return reply(200, {
      state: "pairing",
      qr: "2@e2e-qr-code",
      ...(bridgeCodes.has(household) ? { code: "E2EC-0DE1" } : {}),
    });
  }
  const m = url.pathname.match(/^\/bot([^/]+)\/(\w+)$/);
  if (!m) return reply(404, { ok: false, description: "Not Found" });
  const [, token, method] = m;
  const body = await readJson(req);
  if (token.includes("bad")) return reply(401, { ok: false, description: "Unauthorized" });
  switch (method) {
    case "getMe":
      return reply(200, { ok: true, result: { id: 1, is_bot: true, username: "homy_e2e_bot" } });
    case "getUpdates": {
      // Answer within a second, so new updates come through quickly.
      for (let i = 0; i < 10; i++) {
        const ready = (queued.get(token) ?? []).filter((u) => u.update_id >= (body.offset ?? 0));
        if (ready.length) {
          queued.set(token, []);
          return reply(200, { ok: true, result: ready });
        }
        await new Promise((r) => setTimeout(r, 100));
      }
      return reply(200, { ok: true, result: [] });
    }
    case "getFile":
      return reply(200, {
        ok: true,
        result: { file_id: body.file_id, file_path: `photos/${body.file_id}.jpg` },
      });
    case "sendMessage":
      sent.push({ token, chat_id: body.chat_id, text: body.text });
      return reply(200, { ok: true, result: { message_id: sent.length } });
    default:
      return reply(200, { ok: true, result: true });
  }
}).listen(telegramPort, "127.0.0.1");

// A fake IMAP server (plain TCP): any user logs in with the password "app-pass"; tests deliver
// mail with POST /e2e/imap/deliver {user, raw, date?} on the fake Telegram server above.
const imapPort = Number(process.env.E2E_IMAP_PORT ?? "8792");
const mailboxes = new Map(); // user -> [{uid, raw, date}]
const imapDate = (d) => {
  const m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const [dd, mon, yyyy] = d.split("-");
  return new Date(Date.UTC(Number(yyyy), m.indexOf(mon), Number(dd)));
};
createTcpServer((sock) => {
  let user = null;
  let buf = "";
  sock.write("* OK [CAPABILITY IMAP4rev1] fake ready\r\n");
  sock.on("error", () => {});
  sock.on("data", (chunk) => {
    buf += chunk.toString("utf8");
    let i = buf.indexOf("\r\n");
    while (i >= 0) {
      const line = buf.slice(0, i);
      buf = buf.slice(i + 2);
      i = buf.indexOf("\r\n");
      const [tag, cmd = "", ...rest] = line.split(" ");
      const args = rest.join(" ");
      const ok = (pre = "") => sock.write(`${pre}${tag} OK done\r\n`);
      const box = () => mailboxes.get(user) ?? [];
      switch (cmd.toUpperCase()) {
        case "CAPABILITY":
          ok("* CAPABILITY IMAP4rev1\r\n");
          break;
        case "LOGIN": {
          const [u, p] = args.split(" ").map((s) => s.replace(/^"|"$/g, ""));
          if (p === "app-pass") {
            user = u;
            ok();
          } else sock.write(`${tag} NO [AUTHENTICATIONFAILED] Invalid credentials\r\n`);
          break;
        }
        case "SELECT": {
          const b = box();
          ok(
            `* ${b.length} EXISTS\r\n* 0 RECENT\r\n* OK [UIDVALIDITY 1] ok\r\n* OK [UIDNEXT ${b.length + 1}] ok\r\n`,
          );
          break;
        }
        case "UID": {
          const [sub, ...q] = rest;
          const b = box();
          if (sub.toUpperCase() === "SEARCH") {
            let uids;
            if (q[0] === "UID") {
              const from = Number(q[1].split(":")[0]);
              uids = b.filter((m) => m.uid >= from).map((m) => m.uid);
              if (!uids.length && b.length) uids = [b.at(-1).uid];
            } else if (q[0] === "SINCE") {
              const since = imapDate(q[1]);
              uids = b.filter((m) => new Date(m.date) >= since).map((m) => m.uid);
            } else uids = b.map((m) => m.uid);
            ok(`* SEARCH${uids.map((u) => ` ${u}`).join("")}\r\n`);
          } else if (sub.toUpperCase() === "FETCH") {
            const uid = Number(q[0]);
            const idx = b.findIndex((m) => m.uid === uid);
            if (idx >= 0) {
              const m = b[idx];
              sock.write(`* ${idx + 1} FETCH (UID ${uid} BODY[] {${m.raw.length}}\r\n`);
              sock.write(m.raw);
              sock.write(")\r\n");
            }
            ok();
          } else sock.write(`${tag} BAD unknown\r\n`);
          break;
        }
        case "LOGOUT":
          sock.end(`* BYE\r\n${tag} OK done\r\n`);
          break;
        case "NOOP":
          ok();
          break;
        default:
          sock.write(`${tag} BAD unknown\r\n`);
      }
    }
  });
}).listen(imapPort, "127.0.0.1");

// A fake SMTP server (plain TCP) for calendar invitations and mail the assistant sends: messages are listed with
// GET /e2e/mail?to= on the fake Telegram server above.
const smtpPort = Number(process.env.E2E_SMTP_PORT ?? "8793");
const outbox = []; // [{to: [addr], data}]
createTcpServer((sock) => {
  sock.setEncoding("utf8");
  sock.write("220 fake ESMTP\r\n");
  let buf = "";
  let to = [];
  let data = null; // the message while in DATA
  sock.on("data", (chunk) => {
    buf += chunk;
    let i = buf.indexOf("\r\n");
    while (i >= 0) {
      const line = buf.slice(0, i);
      buf = buf.slice(i + 2);
      if (data !== null) {
        if (line === ".") {
          outbox.push({ to, data });
          to = [];
          data = null;
          sock.write("250 queued\r\n");
        } else data += `${line.startsWith("..") ? line.slice(1) : line}\r\n`;
      } else {
        const cmd = line.toUpperCase();
        if (cmd.startsWith("EHLO"))
          sock.write("250-fake\r\n250-AUTH PLAIN LOGIN XOAUTH2\r\n250 8BITMIME\r\n");
        // Connected accounts log in to send: any credentials do.
        else if (cmd.startsWith("AUTH ")) sock.write("235 accepted\r\n");
        else if (cmd.startsWith("RCPT TO:")) {
          to.push(line.slice(8).trim().replace(/^<|>$/g, ""));
          sock.write("250 OK\r\n");
        } else if (cmd.startsWith("DATA")) {
          data = "";
          sock.write("354 go on\r\n");
        } else if (cmd.startsWith("QUIT")) {
          sock.end("221 bye\r\n");
        } else sock.write("250 OK\r\n");
      }
      i = buf.indexOf("\r\n");
    }
  });
  sock.on("error", () => {});
}).listen(smtpPort, "127.0.0.1");

// One server per data folder: a run next to another checkout's gives its own (`E2E_DATA_DIR`).
const dataDir = process.env.E2E_DATA_DIR ?? join(root, "e2e", ".data");
const storageRoot = join(dataDir, "storages");
mkdirSync(storageRoot, { recursive: true });

const child = spawn(
  "cargo",
  ["run", "-q", "--manifest-path", join(root, "server", "Cargo.toml"), "-p", "homy-api"],
  {
    cwd: root,
    stdio: "inherit",
    env: {
      ...env,
      DATABASE_URL: url.toString(),
      HOMY_BIND: `127.0.0.1:${process.env.E2E_API_PORT ?? "8790"}`,
      HOMY_DATA_DIR: dataDir,
      HOMY_ALLOWED_ORIGINS: process.env.E2E_APP_URL ?? "http://localhost:7420",
      HOMY_ALLOW_SIGNUP: "true",
      // Failed jobs retry after 1 s, 2 s, 4 s… so failures show within a test.
      HOMY_JOB_RETRY_SECS: "1",
      HOMY_ADMIN_EMAILS: "admin@e2e.test",
      // Admins may connect folders under it as storages (storage.spec.ts).
      HOMY_STORAGE_ROOTS: storageRoot,
      HOMY_AI_PROVIDER: "off",
      // Tiny models served from files, so Installation → Models downloads without the network.
      HOMY_MODEL_CATALOG: join(root, "e2e", "fixtures", "models", "catalog.json"),
      HOMY_TELEGRAM_API: `http://127.0.0.1:${telegramPort}`,
      HOMY_WA_BRIDGE_URL: `http://127.0.0.1:${telegramPort}/bridge`,
      HOMY_WA_BRIDGE_SECRET: BRIDGE_SECRET,
      HOMY_SMTP_URL: `smtp://127.0.0.1:${smtpPort}`,
      HOMY_SMTP_FROM: "Homy <homy@e2e.test>",
      RUST_LOG: "warn",
    },
  },
);
for (const sig of ["SIGINT", "SIGTERM"]) process.on(sig, () => child.kill(sig));
child.on("exit", (code) => process.exit(code ?? 0));
