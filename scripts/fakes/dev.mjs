// The API behind the app's Dev button (`apps/homy/src/dev`), under `/dev/` on the fakes' port:
// - GET  /dev/status                        which API these fakes serve
// - POST /dev/sessions {household, user}    a session as that member
// - GET  /dev/state?household=&user=        the member's chats and mail
// - POST /dev/send {household, user, channel, text, files}   a message from the member's chat
// - POST /dev/mail {to, from, subject, text, files}          a mail in a fake mailbox
// - POST /dev/whatsapp/scan {household}     "scan" the WhatsApp QR code
// - POST /dev/whatsapp/unlink {household}   the phone drops Homy's linked device
// - POST /dev/failures {household, user, kind, on}   a simulated outage (`FAILURES`)
// - GET  /dev/snapshots, POST /dev/snapshots/{save,restore,delete} {name}   (dev-snapshots.mjs)
// - GET  /dev/files/<id>                    a file sent from a chat
// It writes sessions straight into the development database, so it only answers this computer
// (loopback `Host`) and the development app (`Origin`), or scripts, which send no `Origin`.
import { createHash, createHmac, randomBytes, randomUUID } from "node:crypto";
import pg from "pg";
import PostalMime from "postal-mime";
import { mime } from "../../dev/seed/lib/mail.ts";

const CHANNELS = ["telegram", "whatsapp"];
/** What can be made to fail: the household's channels, and the member's mail. */
const FAILURES = ["telegram", "whatsapp", "mailbox", "mail"];
/** Messages kept for each chat. */
const HISTORY = 200;
const TYPING_MS = 90_000;
const LOOPBACK = /^(localhost|127\.0\.0\.1|\[::1\])(:\d+)?$/;

/** Whether a request may use the dev API: from this computer, and from the app or a script. */
export function allowed(headers, origins) {
  if (!LOOPBACK.test(headers.host ?? "")) return false;
  return headers.origin === undefined || origins.includes(headers.origin);
}

/** Whether the server has an AI provider from its environment. */
export function aiFromEnv(env) {
  const provider = env.HOMY_AI_PROVIDER || "claude";
  if (provider === "off") return false;
  if (provider === "ollama") return true;
  return !!(provider === "openai" ? env.OPENAI_API_KEY : env.ANTHROPIC_API_KEY);
}

/** A stable number for a member's simulated phone. */
function phoneFor(channel, household, user) {
  const h = createHash("sha256").update(`${household}:${user}`).digest();
  const n = h.readUInt32BE(0);
  return channel === "telegram"
    ? String(800_000_000 + (n % 100_000_000))
    : `4178${String(n % 10_000_000).padStart(7, "0")}`;
}

/** What the dev API must remember across restarts (saved by the dev server). */
export const emptyState = () => ({ phones: {}, chats: {}, lastUpdate: 0 });

/**
 * `env` is the API's environment, `state` what `emptyState` describes, and `save` is called when it
 * changes. `snapshots` (`createSnapshots`) is absent where the data can't be saved (e2e).
 */
export function createDev({
  env,
  apiUrl,
  origins,
  bridgeSecret,
  mail,
  state,
  snapshots,
  save = () => {},
}) {
  const pool = new pg.Pool({ connectionString: env.DATABASE_URL, max: 3 });
  // `dev:seed` drops the database under idle connections: the next query opens a new one.
  pool.on("error", () => {});
  const one = async (sql, args) => (await pool.query(sql, args)).rows[0];
  const files = new Map(); // id -> {bytes, type}
  const failures = new Set(); // `<kind>:<bot token, household or address>`
  const typing = new Map(); // chat key -> since when
  const parsed = new WeakMap(); // outbox message -> its content

  const chatKey = (channel, scope, id) => `${channel}:${scope}:${id}`;
  const record = (key, message) => {
    const list = state.chats[key] ?? [];
    // `at` also orders and identifies messages: never twice the same.
    const at = Math.max(Date.now(), (list.at(-1)?.at ?? 0) + 1);
    state.chats[key] = [...list, { at, ...message }].slice(-HISTORY);
    save();
  };

  /** The member's simulated phone: the chat they already linked, else a number of its own. */
  async function phone(channel, household, user) {
    const slot = `${channel}:${household}:${user}`;
    if (!state.phones[slot]) {
      const link = await one(
        `SELECT external_id FROM channel_links WHERE household_id = $1 AND user_id = $2 AND channel = $3
         ORDER BY created_at DESC LIMIT 1`,
        [household, user, channel],
      );
      state.phones[slot] = link?.external_id ?? phoneFor(channel, household, user);
      save();
    }
    return state.phones[slot];
  }

  const settings = (household) =>
    one(
      `SELECT telegram_token, telegram_offset::text, whatsapp_mode, whatsapp_number
       FROM channel_settings WHERE household_id = $1`,
      [household],
    );

  async function member(household, user) {
    const m =
      household &&
      user &&
      (await one(
        `SELECT u.name, u.email, m.channels_allowed FROM household_members m
         JOIN users u ON u.id = m.user_id WHERE m.household_id = $1 AND m.user_id = $2`,
        [household, user],
      ));
    if (!m) throw Object.assign(new Error("not a member of this household"), { status: 404 });
    return m;
  }

  const failureKey = (kind, scope) => `${kind}:${scope}`.toLowerCase();
  /** What each outage concerns, for a member of a household. */
  const failureKeys = (household, m, s) => ({
    telegram: failureKey("telegram", s?.telegram_token),
    whatsapp: failureKey("whatsapp", household),
    mailbox: failureKey("mailbox", m.email),
    mail: failureKey("mail", m.email),
  });
  async function setFailure({ household, user, kind, on }) {
    if (!FAILURES.includes(kind)) throw Object.assign(new Error("unknown outage"), { status: 400 });
    const m = await member(household, user);
    const key = failureKeys(household, m, await settings(household))[kind];
    if (on) failures.add(key);
    else failures.delete(key);
  }

  async function mailContent(m) {
    if (!parsed.has(m)) {
      const p = await PostalMime.parse(m.data);
      parsed.set(m, {
        at: Date.parse(m.at) || 0,
        from: p.from?.name || p.from?.address || "",
        subject: p.subject ?? "",
        text: p.text ?? (p.html ?? "").replace(/<[^>]+>/g, " ").trim(),
        attachments: p.attachments.map((a) => a.filename ?? "attachment"),
      });
    }
    return parsed.get(m);
  }

  async function memberState(household, user) {
    const m = await member(household, user);
    const s = await settings(household);
    const links = (
      await pool.query(
        "SELECT channel, external_id FROM channel_links WHERE household_id = $1 AND user_id = $2",
        [household, user],
      )
    ).rows;
    const ai =
      aiFromEnv(env) ||
      (
        await one("SELECT EXISTS (SELECT 1 FROM ai_providers WHERE household_id = $1) AS yes", [
          household,
        ])
      ).yes;
    const channels = {};
    for (const channel of CHANNELS) {
      const id = await phone(channel, household, user);
      const scope = channel === "telegram" ? s?.telegram_token : household;
      const key = chatKey(channel, scope, id);
      channels[channel] = {
        phone: id,
        configured:
          channel === "telegram"
            ? !!s?.telegram_token
            : s?.whatsapp_mode === "bridge" && !!s.whatsapp_number,
        linked: links.some((l) => l.channel === channel && l.external_id === id),
        typing: Date.now() - (typing.get(key) ?? 0) < TYPING_MS,
        messages: state.chats[key] ?? [],
      };
    }
    const mailbox = await one(
      `SELECT EXISTS (SELECT 1 FROM connections WHERE household_id = $1 AND user_id = $2
         AND 'mail' = ANY(services)) AS yes`,
      [household, user],
    );
    const received = mail.smtp.outbox.filter((o) =>
      o.to.some((t) => t.toLowerCase() === m.email.toLowerCase()),
    );
    const keys = failureKeys(household, m, s);
    return {
      ai,
      failures: FAILURES.filter((k) => failures.has(keys[k])),
      channels_allowed: m.channels_allowed,
      channels,
      mail: {
        address: m.email,
        connected: mailbox.yes,
        password: mail.password,
        imap_port: mail.imapPort,
        smtp_port: mail.smtpPort,
        messages: await Promise.all(received.slice(-50).map(mailContent)),
      },
    };
  }

  async function openSession({ household, user }) {
    await member(household, user);
    const token = `hs_${randomBytes(32).toString("base64url")}`;
    await pool.query(
      `INSERT INTO sessions (id, user_id, token_hash, user_agent, expires_at)
       VALUES ($1, $2, $3, 'Homy dev tools', now() + interval '30 days')`,
      [randomUUID(), user, createHash("sha256").update(token).digest()],
    );
    return { token };
  }

  /** Keeps a file a chat sends; its id is also the Telegram file id. */
  function keep(file) {
    const id = `file_${randomUUID()}`;
    files.set(id, { bytes: Buffer.from(file.base64, "base64"), type: file.type });
    return { id, name: file.name, type: file.type };
  }

  function telegramUpdates({ id, name, text, sent }) {
    const base = () => ({
      message_id: state.lastUpdate,
      date: Math.floor(Date.now() / 1000),
      chat: { id: Number(id), type: "private" },
      from: { id: Number(id), first_name: name },
    });
    if (!sent.length) return [{ ...base(), text }];
    // Telegram turns photos into JPEG; other images travel as documents here.
    const photos = sent.every((f) => f.type === "image/jpeg");
    const group = photos && sent.length > 1 ? { media_group_id: randomUUID() } : {};
    return sent.map((f, i) => {
      const file_size = files.get(f.id).bytes.length;
      return {
        ...base(),
        ...group,
        ...(i === 0 && text ? { caption: text } : {}),
        ...(photos
          ? { photo: [{ file_id: f.id, file_size }] }
          : { document: { file_id: f.id, file_size, file_name: f.name, mime_type: f.type } }),
      };
    });
  }

  async function send({ household, user, channel, text = "", files: attached = [] }, queue) {
    if (!CHANNELS.includes(channel))
      throw Object.assign(new Error("unknown channel"), { status: 400 });
    const m = await member(household, user);
    const s = await settings(household);
    const id = await phone(channel, household, user);
    const name = m.name.split(" ")[0];
    const scope = channel === "telegram" ? s?.telegram_token : household;
    if (!scope) throw Object.assign(new Error(`${channel} is not set up`), { status: 409 });
    if (channel === "whatsapp" && failures.has(failureKey("whatsapp", household)))
      throw Object.assign(new Error("WhatsApp is down (simulated)"), { status: 503 });
    const key = chatKey(channel, scope, id);
    const sent = attached.map(keep);
    record(key, { from: "member", text, files: sent });
    typing.set(key, Date.now());

    if (channel === "telegram") {
      for (const message of telegramUpdates({ id, name, text, sent })) {
        // Always past what the server has read, whatever the clock or a restored database says.
        state.lastUpdate = Math.max(Date.now(), state.lastUpdate + 1, Number(s.telegram_offset));
        queue(scope, { update_id: state.lastUpdate, message });
      }
      save();
      return;
    }
    const bodies = sent.length
      ? sent.map((f, i) => ({
          from: id,
          name,
          file: { filename: f.name, mime: f.type, data: files.get(f.id).bytes.toString("base64") },
          ...(i === 0 && text ? { caption: text } : {}),
        }))
      : [{ from: id, name, text }];
    for (const body of bodies) {
      const raw = JSON.stringify(body);
      const sig = createHmac("sha256", bridgeSecret).update(raw).digest("hex");
      const r = await fetch(`${apiUrl}/api/channels/whatsapp/${household}/bridge`, {
        method: "POST",
        headers: { "content-type": "application/json", "x-homy-signature": `sha256=${sig}` },
        body: raw,
      });
      if (!r.ok) {
        typing.delete(key);
        throw Object.assign(new Error(`Homy refused the message: ${r.status}`), { status: 502 });
      }
    }
  }

  function deliver({ to, from, subject, text, files: attached = [] }) {
    const raw = mime({
      from: from || "Someone <someone@example.com>",
      to,
      subject: subject || "(no subject)",
      date: new Date(),
      text: text ?? "",
      attachments: attached.map((f) => ({
        name: f.name,
        type: f.type || "application/octet-stream",
        bytes: Buffer.from(f.base64, "base64"),
      })),
    });
    return { uid: mail.deliver(to, raw) };
  }

  return {
    /** A file sent from a chat, for the Telegram Bot API's download. */
    file: (id) => files.get(id),
    /** Whether `scope` (a bot token, a household or an address) has that simulated outage. */
    failing: (kind, scope) => failures.has(failureKey(kind, scope)),
    typing: (token, chat) => typing.set(chatKey("telegram", token, chat), Date.now()),
    /** What Homy sent; `format` is how its text is marked up. */
    received(channel, scope, chat, text, format) {
      const key = chatKey(channel, scope, chat);
      typing.delete(key);
      record(key, { from: "homy", text, format });
    },
    async handle(req, res, path, query, { readJson, queue, linkBridge }) {
      const origin = req.headers.origin;
      const reply = (status, value) => {
        res.writeHead(status, {
          "content-type": "application/json",
          "cache-control": "no-store",
          vary: "origin",
          ...(origin && origins.includes(origin)
            ? {
                "access-control-allow-origin": origin,
                "access-control-allow-headers": "content-type",
              }
            : {}),
        });
        res.end(JSON.stringify(value));
      };
      if (!allowed(req.headers, origins)) return reply(403, { error: "not the development app" });
      if (req.method === "OPTIONS") return reply(200, {});
      try {
        const route = `${req.method} ${path}`;
        if (route === "GET /dev/status") return reply(200, { api: apiUrl });
        if (route === "GET /dev/snapshots")
          return reply(200, { available: !!snapshots, items: snapshots?.list() ?? [] });
        // The database is being copied: a query now would get in the way.
        if (snapshots?.busy) return reply(503, { error: "The development data is being copied" });
        if (route === "GET /dev/state")
          return reply(200, await memberState(query.get("household"), query.get("user")));
        const file = path.match(/^\/dev\/files\/([\w-]+)$/);
        if (file && req.method === "GET") {
          const f = files.get(file[1]);
          if (!f) return reply(404, { error: "gone" });
          // Shown as an image only: never as a page of this origin.
          res.writeHead(200, {
            "content-type": f.type.startsWith("image/") ? f.type : "application/octet-stream",
            "content-security-policy": "sandbox",
            "x-content-type-options": "nosniff",
          });
          return res.end(f.bytes);
        }
        if (req.method !== "POST") return reply(404, { error: "not found" });
        const body = await readJson(req);
        if (path === "/dev/sessions") return reply(200, await openSession(body));
        if (path === "/dev/send") {
          await send(body, queue);
          return reply(200, { ok: true });
        }
        if (path === "/dev/mail") return reply(200, deliver(body));
        if (path === "/dev/whatsapp/scan" || path === "/dev/whatsapp/unlink") {
          linkBridge(body.household, path.endsWith("scan"));
          return reply(200, { ok: true });
        }
        if (path === "/dev/failures") {
          await setFailure(body);
          return reply(200, { ok: true });
        }
        const action = path.match(/^\/dev\/snapshots\/(save|restore|delete)$/)?.[1];
        if (action && snapshots) {
          if (action === "save") await snapshots.save(body.name);
          else if (action === "delete") await snapshots.remove(body.name);
          else {
            await snapshots.restore(body.name);
            // The caller's session may be newer than the snapshot, and so may the caller.
            const session = await openSession(body).catch(() => ({ token: null }));
            return reply(200, session);
          }
          return reply(200, { ok: true });
        }
        return reply(404, { error: "not found" });
      } catch (e) {
        return reply(e.status ?? 500, { error: e.message });
      }
    },
  };
}
