// Channels: the household's Telegram bot and WhatsApp (both fakes of `pnpm server`), and every
// member's chat on each, linked the way members do it: a code sent from the chat. The app's Dev
// button opens these same chats.
import { FAKES_URL } from "../config.ts";
import type { Member, Seed } from "../context.ts";
import { until } from "../lib/api.ts";

const fake = async (path: string, body: unknown) => {
  const r = await fetch(FAKES_URL + path, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!r.ok) throw new Error(`${path} → ${r.status} ${await r.text()}`);
};

async function link(seed: Seed, m: Member, channel: "telegram" | "whatsapp") {
  const { code } = await m.api.post<{ code: string }>("/api/channels/link-codes", {
    channel,
    lang: m.language,
    tz: "Europe/Zurich",
  });
  await fake("/dev/send", {
    household: seed.householdId,
    user: m.id,
    channel,
    text: `${channel === "telegram" ? "/start" : "link"} ${code}`,
  });
  await until(`${m.name}'s ${channel} link`, async () =>
    (await m.api.get<{ channel: string }[]>("/api/channels/links")).some(
      (l) => l.channel === channel,
    ),
  );
}

export default async function channels(seed: Seed) {
  const { olivier } = seed.users;
  await olivier.api.put("/api/channels/telegram", {
    token: "7000000001:DEV-bossel-homy-bot-token-xx",
  });

  // WhatsApp through the bridge: the owner pairs the spare phone (the fake "scans" the QR code).
  await olivier.api.post("/api/channels/whatsapp/pair", {});
  await fake("/fake/bridge/link", { household: seed.householdId });
  await until("the WhatsApp bridge", async () => {
    const p = await olivier.api.get<{ state: string }>("/api/channels/whatsapp/pair");
    return p.state === "connected";
  });

  for (const m of Object.values(seed.users)) {
    const { channels_allowed } = await olivier.api.get<{ id: string; channels_allowed: boolean }>(
      `/api/households/current/members/${m.id}/policy`,
    );
    if (!channels_allowed) {
      seed.log(`${m.name}: chat channels are off`);
      continue;
    }
    // One code at a time: a new one replaces the member's last.
    await link(seed, m, "telegram");
    await link(seed, m, "whatsapp");
    seed.log(`${m.name}: Telegram and WhatsApp chats linked`);
  }
}
