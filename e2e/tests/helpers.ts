import http from "node:http";
import type { AddressInfo } from "node:net";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import zlib from "node:zlib";
import { type Browser, expect, type Page } from "@playwright/test";
import { API_URL, IMAP_PORT, SMTP_PORT, TELEGRAM_URL } from "../playwright.config";

export { API_URL, IMAP_PORT, SMTP_PORT, TELEGRAM_URL };

/** `HOMY_STORAGE_ROOTS` of the e2e API (scripts/start-api.mjs). */
export const STORAGE_ROOTS = join(
  process.env.E2E_DATA_DIR ?? fileURLToPath(new URL("../.data", import.meta.url)),
  "storages",
);

export const PASSWORD = "correct horse battery";

/** A JSON call to the API. */
export async function api(method: string, path: string, token?: string, body?: unknown) {
  const r = await fetch(API_URL + path, {
    method,
    headers: {
      "content-type": "application/json",
      ...(token ? { authorization: `Bearer ${token}` } : {}),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const json = await r.json().catch(() => null);
  return { status: r.status, json };
}

/** A multipart upload to the API. */
export async function upload(
  path: string,
  token: string,
  file: { name: string; type: string; bytes: Uint8Array | string },
  fields: Record<string, string> = {},
) {
  const form = new FormData();
  for (const [k, v] of Object.entries(fields)) form.append(k, v);
  form.append("file", new Blob([file.bytes as BlobPart], { type: file.type }), file.name);
  const r = await fetch(API_URL + path, {
    method: "POST",
    headers: { authorization: `Bearer ${token}` },
    body: form,
  });
  return { status: r.status, json: await r.json().catch(() => null) };
}

export interface Member {
  token: string;
  id: string;
  email: string;
  name: string;
}

const unique = () => `${Date.now().toString(36)}${Math.random().toString(36).slice(2, 7)}`;

/**
 * A fresh household for one test: the owner plus members (`child: true` gives a child profile).
 * Every test gets its own, so tests never share data.
 */
export async function household(
  members: { name: string; child?: boolean }[] = [],
  apps?: string[],
): Promise<{ owner: Member; members: Member[] }> {
  const run = unique();
  const reg = await api("POST", "/api/auth/register", undefined, {
    email: `owner-${run}@e2e.test`,
    name: "Nora Keller",
    password: PASSWORD,
    household_name: "Keller",
  });
  expect(reg.status, JSON.stringify(reg.json)).toBe(201);
  const owner: Member = {
    token: reg.json.token,
    id: reg.json.user.id,
    email: reg.json.user.email,
    name: "Nora Keller",
  };
  // Skip the app picker; turn on the apps asked for (all by default).
  await api("PUT", "/api/households/current/apps", owner.token, {
    enabled:
      apps ??
      (await api("GET", "/api/apps/catalog", owner.token)).json.map((a: { id: string }) => a.id),
  });
  const out: Member[] = [];
  for (const [i, m] of members.entries()) {
    const inv = await api("POST", "/api/households/current/invites", owner.token, {
      role: "member",
    });
    const r = await api("POST", "/api/auth/register", undefined, {
      email: `m${i}-${run}@e2e.test`,
      name: m.name,
      password: PASSWORD,
      invite_code: inv.json.code,
    });
    expect(r.status, JSON.stringify(r.json)).toBe(201);
    const member = {
      token: r.json.token,
      id: r.json.user.id,
      email: r.json.user.email,
      name: m.name,
    };
    if (m.child)
      await api("PATCH", `/api/households/current/members/${member.id}/policy`, owner.token, {
        profile: "child",
      });
    out.push(member);
  }
  return { owner, members: out };
}

/** Meter readings, the external app that comes with Homy, for the owner's household. */
export async function externalApp(owner: Member) {
  const r = await api("PUT", "/api/external-apps/homy.meters", owner.token, {
    permissions: ["todo:read", "todo:write"],
  });
  expect(r.status, JSON.stringify(r.json)).toBeLessThan(300);
  return r;
}

/** A page signed in as `member` (the session lives in localStorage), in English by default. */
export async function signedIn(
  browser: Browser,
  member: Member,
  opts: {
    language?: "en" | "fr";
    viewport?: { width: number; height: number };
    /** A phone: the main pointer is a finger. */
    touch?: boolean;
  } = {},
): Promise<Page> {
  const ctx = await browser.newContext({
    ...(opts.viewport && { viewport: opts.viewport }),
    ...(opts.touch && { hasTouch: true, isMobile: true }),
  });
  await ctx.addInitScript(
    ([serverUrl, token, language]) => {
      localStorage.setItem("homy.session", JSON.stringify({ serverUrl, token, householdId: null }));
      localStorage.setItem("homy.language", language);
    },
    [API_URL, member.token, opts.language ?? "en"],
  );
  return ctx.newPage();
}

/** A valid PNG of one colour (`width`×`height`), for photo uploads. */
export function png(width = 64, height = 48, rgb: [number, number, number] = [220, 140, 60]) {
  return pngOf(width, height, () => rgb);
}

/** A valid PNG whose pixel at (x, y) is `pixel(x / width, y / height)`. */
export function pngOf(
  width: number,
  height: number,
  pixel: (x: number, y: number) => [number, number, number],
) {
  const chunk = (type: string, data: Buffer) => {
    const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
    const out = Buffer.alloc(12 + data.length);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    out.writeUInt32BE(zlib.crc32(body), 8 + data.length);
    return out;
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8);
  const rows = Array.from({ length: height }, (_, y) =>
    Buffer.concat([
      Buffer.from([0]),
      Buffer.from(Array.from({ length: width }, (_, x) => pixel(x / width, y / height)).flat()),
    ]),
  );
  const pixels = zlib.deflateSync(Buffer.concat(rows));
  return new Uint8Array(
    Buffer.concat([
      Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
      chunk("IHDR", header),
      chunk("IDAT", pixels),
      chunk("IEND", Buffer.alloc(0)),
    ]),
  );
}

/** Messages the household's bot sent to a Telegram chat (through the e2e fake). */
export async function telegramSent(chatId: string): Promise<{ text: string }[]> {
  return (await fetch(`${TELEGRAM_URL}/e2e/sent?chat_id=${chatId}`)).json();
}

/** The bot token and the next update id of each chat `linkTelegram` linked. */
const telegramChats = new Map<string, { token: string; next: number }>();

/** Messages from a linked Telegram chat to the household's bot, as the e2e fake receives them. */
export async function sendTelegram(chatId: string, messages: object[]) {
  const chat = telegramChats.get(chatId);
  if (!chat) throw new Error(`chat ${chatId} isn't linked`);
  for (const message of messages) {
    const id = chat.next++;
    await fetch(`${TELEGRAM_URL}/e2e/updates`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({
        token: chat.token,
        update: {
          update_id: id,
          message: {
            message_id: id,
            chat: { id: Number(chatId), type: "private" },
            from: { id: Number(chatId), first_name: "E2E" },
            ...message,
          },
        },
      }),
    });
  }
}

/** A file the household's bot can download by its `file_id` (a photo in a message). */
export async function telegramFile(fileId: string, bytes: Uint8Array) {
  await fetch(`${TELEGRAM_URL}/e2e/files`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ file_id: fileId, base64: Buffer.from(bytes).toString("base64") }),
  });
}

/**
 * Connect the household's Telegram bot (the e2e fake) and link `member`'s chat the way a member
 * does: a link code, sent to the bot as `/start <code>`. Returns the chat id.
 */
export async function linkTelegram(owner: Member, member: Member): Promise<string> {
  const token = `${Date.now()}:E2E${Math.random().toString(36).slice(2).padEnd(24, "x")}`;
  const bot = await api("PUT", "/api/channels/telegram", owner.token, { token });
  expect(bot.status, JSON.stringify(bot.json)).toBe(200);
  const code = await api("POST", "/api/channels/link-codes", member.token, {
    channel: "telegram",
    lang: "en",
    tz: "Europe/Zurich",
  });
  expect(code.status, JSON.stringify(code.json)).toBe(201);
  const chatId = String(100000 + Math.floor(Math.random() * 900000));
  await fetch(`${TELEGRAM_URL}/e2e/updates`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      token,
      update: {
        update_id: 1,
        message: {
          message_id: 1,
          chat: { id: Number(chatId), type: "private" },
          from: { id: Number(chatId), first_name: member.name },
          text: `/start ${code.json.code}`,
        },
      },
    }),
  });
  // The bot picks it up on its next poll (bots start within ~10 s).
  await expect
    .poll(async () => (await api("GET", "/api/channels/links", member.token)).json.length, {
      timeout: 30_000,
    })
    .toBe(1);
  telegramChats.set(chatId, { token, next: 2 });
  return chatId;
}

export const ADMIN_EMAIL = "admin@e2e.test";

/**
 * The installation admin (`HOMY_ADMIN_EMAILS` in `scripts/start-api.mjs`): signs in, or registers
 * the account on a fresh database. Returns a session token.
 */
export async function admin(): Promise<string> {
  const login = await api("POST", "/api/auth/login", undefined, {
    email: ADMIN_EMAIL,
    password: PASSWORD,
  });
  if (login.status === 200) return login.json.token;
  const reg = await api("POST", "/api/auth/register", undefined, {
    email: ADMIN_EMAIL,
    name: "Ida Admin",
    password: PASSWORD,
    household_name: "Admin home",
  });
  expect(reg.status, JSON.stringify(reg.json)).toBe(201);
  // Skip the app picker.
  await api("PUT", "/api/households/current/apps", reg.json.token, { enabled: ["documents"] });
  return reg.json.token;
}

/** Settings → AI: the choices of one use, by its name. */
export const aiUse = (page: Page, name: string) => ({
  place: (place: string) =>
    page
      .getByRole("radiogroup", { name, exact: true })
      .or(page.getByRole("group", { name, exact: true }))
      .getByRole("radio", { name: place, exact: true }),
  // A list of names, or a button that opens the cards when there are models of this server to compare.
  model: page
    .getByRole("combobox", { name: `Model · ${name}`, exact: true })
    .or(page.getByRole("button", { name: `Model · ${name}:` })),
  row: page.getByRole("listitem").filter({ has: page.getByText(name, { exact: true }) }),
});

/** Register an Ollama provider at `url` (model "test") and use it for the assistant and search. */
export async function useOllama(token: string, url: string): Promise<string> {
  const r = await api("POST", "/api/ai/providers", token, {
    kind: "ollama",
    base_url: url,
    model: "test",
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  for (const capability of ["chat", "document_reading", "sorting", "embeddings"]) {
    const c = await api("PUT", `/api/ai/capabilities/${capability}`, token, {
      source: "provider",
      provider_id: r.json.id,
    });
    expect(c.status, JSON.stringify(c.json)).toBe(200);
  }
  return r.json.id;
}

/** A fake Ollama that answers every chat with `reply`; close it after the test. */
export async function fakeOllama(reply: string) {
  const server = http.createServer((req, res) => {
    req.resume();
    req.on("end", () => {
      if (req.method !== "POST" || req.url !== "/api/chat") {
        res.writeHead(404).end();
        return;
      }
      res.writeHead(200, { "content-type": "application/json" });
      res.end(
        JSON.stringify({
          message: { role: "assistant", content: reply },
          done_reason: "stop",
          prompt_eval_count: 10,
          eval_count: 5,
        }),
      );
    });
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  return { url: `http://127.0.0.1:${port}`, close: () => server.close() };
}

/** Deliver a message to `user`'s mailbox on the e2e fake IMAP server (password "app-pass"). */
export async function deliverMail(user: string, raw: string, date?: Date) {
  const r = await fetch(`${TELEGRAM_URL}/e2e/imap/deliver`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ user, raw, date: date?.toISOString() }),
  });
  expect(r.status).toBe(200);
}

/** A message from `from`, with a small PDF named `filename` when given. */
export function mailWithPdf(from: string, subject: string, filename?: string): string {
  const id = `${Date.now()}${Math.random().toString(36).slice(2)}`;
  const pdf = Buffer.from("%PDF-1.4\n%%EOF\n").toString("base64");
  return [
    `From: ${from}`,
    "To: me@mail.test",
    `Subject: ${subject}`,
    `Message-ID: <${id}@mail.test>`,
    `Date: ${new Date().toUTCString()}`,
    "MIME-Version: 1.0",
    'Content-Type: multipart/mixed; boundary="b"',
    "",
    "--b",
    "Content-Type: text/plain",
    "",
    "Hello",
    ...(filename
      ? [
          "--b",
          `Content-Type: application/pdf; name="${filename}"`,
          `Content-Disposition: attachment; filename="${filename}"`,
          "Content-Transfer-Encoding: base64",
          "",
          pdf,
        ]
      : []),
    "--b--",
    "",
  ].join("\r\n");
}

/** A message from `from` with attachments, each sent base64-encoded. */
export function mailWith(
  from: string,
  subject: string,
  files: { name: string; mime: string; content: Buffer | string }[],
): string {
  const id = `${Date.now()}${Math.random().toString(36).slice(2)}`;
  return [
    `From: ${from}`,
    "To: me@mail.test",
    `Subject: ${subject}`,
    `Message-ID: <${id}@mail.test>`,
    `Date: ${new Date().toUTCString()}`,
    "MIME-Version: 1.0",
    'Content-Type: multipart/mixed; boundary="b"',
    "",
    "--b",
    "Content-Type: text/plain",
    "",
    "Hello",
    ...files.flatMap((f) => [
      "--b",
      `Content-Type: ${f.mime}; name="${f.name}"`,
      `Content-Disposition: attachment; filename="${f.name}"`,
      "Content-Transfer-Encoding: base64",
      "",
      Buffer.from(f.content).toString("base64"),
    ]),
    "--b--",
    "",
  ].join("\r\n");
}

/** A one-page PDF with one line of text per entry. */
export function textPdf(lines: string[]): Buffer {
  const content = `BT /F1 12 Tf 72 720 Td 16 TL${lines.map((l) => ` (${l}) Tj T*`).join("")} ET`;
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
    `<< /Length ${content.length} >>\nstream\n${content}\nendstream`,
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
  ];
  let out = "%PDF-1.4\n";
  const offsets: number[] = [];
  objects.forEach((o, i) => {
    offsets.push(out.length);
    out += `${i + 1} 0 obj\n${o}\nendobj\n`;
  });
  const xref = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const off of offsets) out += `${String(off).padStart(10, "0")} 00000 n \n`;
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return Buffer.from(out, "latin1");
}

/** Emails the server sent to `to` (through the e2e fake SMTP server), oldest first. */
export async function sentMail(to: string): Promise<{ to: string[]; data: string }[]> {
  return (await fetch(`${TELEGRAM_URL}/e2e/mail?to=${encodeURIComponent(to)}`)).json();
}

/** The space selector at the top of the sidebar (or of the phone's More sheet). */
export const spaceSelector = (page: Page) => page.getByRole("button", { name: /^Spaces shown:/ });

/** Add a space to the selected ones, or take it out (⌘ or Ctrl + click), then close the selector. */
export async function toggleSpace(page: Page, name: string | RegExp) {
  await spaceSelector(page).click();
  await page.getByRole("menuitemcheckbox", { name }).click({ modifiers: ["ControlOrMeta"] });
  await page.keyboard.press("Escape");
}

/** Switch to a space in the selector: it is then the only one selected. */
export async function switchSpace(page: Page, name: string | RegExp) {
  await spaceSelector(page).click();
  await page.getByRole("menuitemcheckbox", { name }).click();
  await expect(page.getByRole("menuitemcheckbox")).toHaveCount(0);
}

type PickedFile = { name: string; mimeType: string; buffer: Buffer };

/**
 * Add files from the window of Photos or Documents (English): opens it, chooses the files, picks
 * `space` when given, and confirms.
 */
export async function addFiles(page: Page, files: PickedFile | PickedFile[], space?: string) {
  await page
    .getByRole("button", { name: /^(Add photos|Upload)$/ })
    .first()
    .click();
  const dialog = page.getByRole("dialog", { name: /^(Add photos|Upload)$/ });
  await dialog.getByTestId("add-files").setInputFiles(files);
  if (space) await dialog.getByRole("button", { name: space, exact: true }).click();
  await dialog.getByRole("button", { name: /^(Add|Upload) \d+ / }).click();
  await expect(dialog).toBeHidden();
}

/** Pick an action from the "…" menu (Options) in a page's header. */
export async function pageOption(page: Page, name: string) {
  await page.getByRole("button", { name: "Options", exact: true }).click();
  await page.getByRole("menuitem", { name, exact: true }).click();
}

/** Open the drawer of the open photo that says when, where and who. */
export const showDetails = (page: Page) =>
  page.getByRole("dialog").getByRole("button", { name: "Details" }).click();

/** The button of Photos that shows the open album and opens the list of albums. */
export const albumPicker = (page: Page) =>
  page
    .locator("main")
    .getByRole("button", { name: /^Album: / })
    .last();

/** Open an album in Photos, or "All photos". */
export async function pickAlbum(page: Page, name: string) {
  await albumPicker(page).click();
  await page.getByRole("option", { name: new RegExp(`^${name}`) }).click();
  await expect(page.getByRole("listbox", { name: "Albums" })).toHaveCount(0);
}

/** "Share…" in the open menu, then the window's tab for links (there is none with one way only). */
export async function shareByLink(page: Page) {
  await page.getByRole("menuitem", { name: "Share…" }).click();
  await expect(page.getByTestId("share-window")).toBeVisible();
  const tab = page.getByRole("tab", { name: "By link" });
  if (await tab.count()) await tab.click();
}
