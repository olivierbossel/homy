// The fakes' HTTP side, for e2e tests and the development data (`dev/`):
// - a fake Telegram Bot API (`/bot<token>/<method>`, files at `/file/bot<token>/photos/<id>.jpg`);
// - a fake WhatsApp bridge (integrations/whatsapp-bridge) under `/bridge`;
// - control endpoints under `/e2e/` (also reachable as `/fake/`):
//   POST /e2e/updates {token, update}      queue an update for a bot (tokens with "bad" are refused)
//   GET  /e2e/sent?chat_id=                what the bots sent
//   POST /e2e/files {file_id, base64}      a file a bot can download
//   POST /e2e/imap/deliver {user, raw, date?}   a message in a fake IMAP mailbox
//   GET  /e2e/mail?to=                     what the fake SMTP server received
//   POST /e2e/bridge/link {household}      "scan" the WhatsApp QR code
//   GET  /e2e/bridge/sent                  what the bridge sent
//   GET  /e2e/slow-file                    120 bytes, over half a minute (a model's download)
// - the API of the app's Dev button under `/dev/`, when given one (dev.mjs);
// - GET /mail: the SMTP outbox as a page, newest first.
import { createServer } from "node:http";

const readJson = (req) =>
  new Promise((resolve) => {
    let body = "";
    req.on("data", (c) => {
      body += c;
    });
    req.on("end", () => resolve(body ? JSON.parse(body) : {}));
  });

const esc = (s) =>
  String(s).replace(
    /[&<>"]/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c],
  );

/** Decodes `=?utf-8?B?…?=` / `=?utf-8?Q?…?=` header words. */
const decodeWords = (s) =>
  s.replace(/=\?([^?]+)\?([BbQq])\?([^?]*)\?=/g, (_, _cs, enc, text) =>
    enc.toUpperCase() === "B"
      ? Buffer.from(text, "base64").toString("utf8")
      : Buffer.from(
          text
            .replace(/_/g, " ")
            .replace(/=([0-9A-Fa-f]{2})/g, (_m, h) => String.fromCharCode(Number.parseInt(h, 16))),
          "latin1",
        ).toString("utf8"),
  );

function mailPage(outbox) {
  const rows = [...outbox]
    .reverse()
    .map((m) => {
      const head = m.data.split(/\r?\n\r?\n/)[0].replace(/\r?\n[ \t]+/g, " ");
      const header = (name) =>
        decodeWords(head.match(new RegExp(`^${name}:\\s*(.*)$`, "im"))?.[1] ?? "");
      return `<details><summary><b>${esc(header("Subject") || "(no subject)")}</b>
        <span>${esc(m.to.join(", "))}</span><time>${esc(m.at ?? "")}</time></summary>
        <p>From: ${esc(header("From"))}</p><pre>${esc(m.data)}</pre></details>`;
    })
    .join("");
  return `<!doctype html><meta charset="utf-8"><title>Fake outbox</title>
  <style>body{font:14px system-ui;margin:2rem;max-width:70rem}summary{cursor:pointer;display:flex;gap:1rem;padding:.5rem 0}
  summary span{color:#555}time{margin-left:auto;color:#888}pre{white-space:pre-wrap;background:#f5f5f5;padding:1rem;font-size:12px}
  details{border-bottom:1px solid #ddd}</style>
  <h1>Fake outbox (${outbox.length})</h1><p>Every mail the Homy server sent. Nothing left this computer.</p>${rows || "<p>No mail yet.</p>"}`;
}

/**
 * Starts the HTTP fakes on 127.0.0.1:`port`. `imap` and `smtp` are the other fakes (for the
 * deliver and outbox endpoints). `bridge.linked` holds the households whose WhatsApp is linked;
 * `onChange` is called when it changes (the dev fakes save it). `dev` is the Dev button's API
 * (`createDev`), which also keeps the chats' history. `telegram` ({api, simulated}) passes the calls of
 * every bot but `simulated` (a token) on to the real Telegram at `api`; unset, every bot is fake.
 */
export function startHttp({
  port,
  imap,
  smtp,
  bridgeSecret,
  botUsername = "homy_e2e_bot",
  bridge = { linked: new Set() },
  onChange = () => {},
  dev,
  telegram,
}) {
  const queued = new Map(); // token -> updates
  const sent = [];
  const bridgeSent = [];
  const bridgeCodes = new Set();
  // Files a bot can download: file_id -> bytes, served at /file/bot<token>/photos/<file_id>.jpg.
  const files = new Map();

  const queue = (token, update) => queued.set(token, [...(queued.get(token) ?? []), update]);
  const linkBridge = (household, linked = true) => {
    if (linked) bridge.linked.add(household);
    else bridge.linked.delete(household);
    onChange();
  };

  /** Passes a bot's call on to the real Telegram, and its answer back. */
  async function passOn(req, res, path) {
    const gone = new AbortController();
    res.on("close", () => gone.abort());
    try {
      const chunks = [];
      for await (const c of req) chunks.push(c);
      const r = await fetch(telegram.api + path, {
        method: req.method,
        headers: { "content-type": req.headers["content-type"] ?? "application/json" },
        body: req.method === "POST" ? Buffer.concat(chunks) : undefined,
        signal: gone.signal,
      });
      const bytes = Buffer.from(await r.arrayBuffer());
      res.writeHead(r.status, {
        "content-type": r.headers.get("content-type") ?? "application/octet-stream",
      });
      res.end(bytes);
    } catch {
      if (res.destroyed) return;
      // Not the error itself: it may name the address, which holds the bot's token.
      res.writeHead(502, { "content-type": "application/json" });
      res.end(JSON.stringify({ ok: false, description: "Telegram can't be reached" }));
    }
  }

  const server = createServer(async (req, res) => {
    const reply = (status, value) => {
      res.writeHead(status, { "content-type": "application/json" });
      res.end(JSON.stringify(value));
    };
    const url = new URL(req.url ?? "/", "http://fake");
    const path = url.pathname.replace(/^\/fake\//, "/e2e/");
    if (dev && path.startsWith("/dev/"))
      return dev.handle(req, res, path, url.searchParams, { readJson, queue, linkBridge });
    if (path === "/mail" || path === "/") {
      res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
      return res.end(mailPage(smtp.outbox));
    }
    if (path === "/e2e/files") {
      const { file_id, base64 } = await readJson(req);
      files.set(file_id, Buffer.from(base64, "base64"));
      return reply(200, { ok: true });
    }
    const bot = path.match(/^(?:\/file)?\/bot([^/]+)\/./)?.[1];
    if (telegram && bot && bot !== telegram.simulated && !dev?.failing("telegram", bot))
      return passOn(req, res, path);
    const file = path.match(/^\/file\/bot[^/]+\/(?:photos|documents)\/(.+)\.\w+$/);
    if (file) {
      const sent = dev?.file(file[1]);
      const bytes = files.get(file[1]) ?? sent?.bytes;
      if (!bytes) return reply(404, { ok: false, description: "Not Found" });
      res.writeHead(200, { "content-type": sent?.type || "image/jpeg" });
      return res.end(bytes);
    }
    if (path === "/e2e/slow-file") {
      res.writeHead(200, { "content-length": "120" });
      let left = 120;
      const drip = setInterval(() => {
        res.write(".");
        if (--left === 0) res.end();
      }, 250);
      return res.on("close", () => clearInterval(drip));
    }
    if (path === "/e2e/updates") {
      const { token, update } = await readJson(req);
      queue(token, update);
      return reply(200, { ok: true });
    }
    if (path === "/e2e/imap/deliver") {
      const { user, raw, date } = await readJson(req);
      return reply(200, { uid: imap.deliver(user, raw, date) });
    }
    if (path === "/e2e/mail") {
      const to = url.searchParams.get("to");
      return reply(
        200,
        smtp.outbox.filter((m) => !to || m.to.includes(to)),
      );
    }
    if (path === "/e2e/sent") {
      const chat = url.searchParams.get("chat_id");
      return reply(
        200,
        sent.filter((m) => !chat || String(m.chat_id) === chat),
      );
    }
    // The WhatsApp bridge: pairing shows a QR code until POST /e2e/bridge/link {household}
    // "scans" it; sent messages: GET /e2e/bridge/sent.
    if (path === "/e2e/bridge/link") {
      const { household } = await readJson(req);
      linkBridge(household);
      return reply(200, { ok: true });
    }
    if (path === "/e2e/bridge/sent") return reply(200, bridgeSent);
    const session = path.match(/^\/bridge\/sessions\/([0-9a-f-]+)(\/send)?$/);
    if (session) {
      if (req.headers.authorization !== `Bearer ${bridgeSecret}`)
        return reply(401, { error: "unauthorized" });
      const [, household, send] = session;
      if (dev?.failing("whatsapp", household)) return reply(503, { error: "down (simulated)" });
      if (send) {
        const message = await readJson(req);
        bridgeSent.push({ household, ...message });
        dev?.received("whatsapp", household, message.to, message.text, "whatsapp");
        res.writeHead(204);
        return res.end();
      }
      if (req.method === "DELETE") {
        bridge.linked.delete(household);
        onChange();
        res.writeHead(204);
        return res.end();
      }
      const body = req.method === "POST" ? await readJson(req) : {};
      if (bridge.linked.has(household))
        return reply(200, { state: "connected", number: "41790001122", name: "Homy Family" });
      // Like the real bridge, the pairing code stays in the session until the phone is linked.
      if (body.phone) bridgeCodes.add(household);
      return reply(200, {
        state: "pairing",
        qr: "2@e2e-qr-code",
        ...(bridgeCodes.has(household) ? { code: "E2EC-0DE1" } : {}),
      });
    }
    const m = path.match(/^\/bot([^/]+)\/(\w+)$/);
    if (!m) return reply(404, { ok: false, description: "Not Found" });
    const [, token, method] = m;
    const body = await readJson(req);
    if (token.includes("bad")) return reply(401, { ok: false, description: "Unauthorized" });
    if (dev?.failing("telegram", token))
      return reply(503, { ok: false, description: "Service Unavailable (simulated)" });
    switch (method) {
      case "getMe":
        return reply(200, { ok: true, result: { id: 1, is_bot: true, username: botUsername } });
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
      case "getFile": {
        const type = dev?.file(body.file_id)?.type ?? "image/jpeg";
        return reply(200, {
          ok: true,
          result: {
            file_id: body.file_id,
            file_path:
              type === "image/jpeg"
                ? `photos/${body.file_id}.jpg`
                : `documents/${body.file_id}.bin`,
          },
        });
      }
      case "sendChatAction":
        dev?.typing(token, body.chat_id);
        return reply(200, { ok: true, result: true });
      case "sendMessage":
        sent.push({ token, chat_id: body.chat_id, text: body.text });
        dev?.received(
          "telegram",
          token,
          body.chat_id,
          body.text,
          body.parse_mode === "HTML" ? "html" : "plain",
        );
        return reply(200, { ok: true, result: { message_id: sent.length } });
      default:
        return reply(200, { ok: true, result: true });
    }
  }).listen(port, "127.0.0.1");
  return { sent, bridgeSent, server };
}
