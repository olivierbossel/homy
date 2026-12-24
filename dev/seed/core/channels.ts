// Channels: the household's Telegram bot and WhatsApp (both fakes of `pnpm dev:server`), with
// Sébastien's Telegram chat and Gisèle's WhatsApp chat linked the way members do it.
import { createHmac } from "node:crypto";
import { BRIDGE_SECRET, FAKES_URL } from "../config.ts";
import type { Seed } from "../context.ts";
import { apiBase, until } from "../lib/api.ts";

const fake = (path: string, body: unknown) =>
  fetch(FAKES_URL + path, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });

export default async function channels(seed: Seed) {
  const { olivier, gisele } = seed.users;

  // Telegram: the owner sets the bot up; Sébastien sends `/start <code>` from his chat.
  const token = "7000000001:DEV-bossel-homy-bot-token-xx";
  await olivier.api.put("/api/channels/telegram", { token });
  for (const m of Object.values(seed.users)) {
    if (!m.telegram) continue;
    const code = await m.api.post<{ code: string }>("/api/channels/link-codes", {
      channel: "telegram",
      lang: m.language,
      tz: "Europe/Zurich",
    });
    const chat = 700_100 + Object.keys(seed.users).indexOf(m.key);
    await fake("/fake/updates", {
      token,
      update: {
        update_id: 1,
        message: {
          message_id: 1,
          chat: { id: chat, type: "private" },
          from: { id: chat, first_name: m.name.split(" ")[0] },
          text: `/start ${code.code}`,
        },
      },
    });
    await until(
      `${m.name}'s Telegram link`,
      async () => (await m.api.get<unknown[]>("/api/channels/links")).length > 0,
    );
    seed.log(`Telegram: ${m.name}'s chat ${chat} linked`);
  }

  // WhatsApp through the bridge: the owner pairs the spare phone (the fake "scans" the QR code).
  await olivier.api.post("/api/channels/whatsapp/pair", {});
  await fake("/fake/bridge/link", { household: seed.householdId });
  await until("the WhatsApp bridge", async () => {
    const p = await olivier.api.get<{ state: string }>("/api/channels/whatsapp/pair");
    return p.state === "connected";
  });
  // Gisèle links her chat: she sends "link <code>" from her phone, the bridge forwards it.
  const code = await gisele.api.post<{ code: string }>("/api/channels/link-codes", {
    channel: "whatsapp",
  });
  const raw = JSON.stringify({ from: "41791234567", name: "Gisèle", text: `link ${code.code}` });
  const sig = `sha256=${createHmac("sha256", BRIDGE_SECRET).update(raw).digest("hex")}`;
  const r = await fetch(`${apiBase()}/api/channels/whatsapp/${seed.householdId}/bridge`, {
    method: "POST",
    headers: { "content-type": "application/json", "x-homy-signature": sig },
    body: raw,
  });
  if (!r.ok) seed.warn(`Gisèle's WhatsApp link: ${r.status} ${await r.text()}`);
  else seed.log("WhatsApp: the household's number +41 79 000 11 22, Gisèle's chat linked");
}
