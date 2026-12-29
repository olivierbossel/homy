// Connected accounts: Olivier and Gisèle connect their mail (the fake IMAP/SMTP servers of
// `pnpm server`). Their bills and papers reach the Inbox like real mail does.
import { IMAP_PORT, MAIL_PASSWORD, SMTP_PORT } from "../config.ts";
import type { Seed } from "../context.ts";
import type { Row } from "../lib/api.ts";

const MONITORS = [
  { kind: "invitations" },
  { kind: "bills", from: "swisscom,groupemutuel,romande-energie,serafe,digitec" },
  { kind: "documents", from: "vaudoise,ep-pully" },
];

export default async function connections(seed: Seed) {
  for (const m of Object.values(seed.users)) {
    if (!m.mailbox) continue;
    const c = await m.api.post<Row>("/api/connections", {
      provider: "other",
      account: m.email,
      password: MAIL_PASSWORD,
      services: ["mail"],
      servers: {
        imap: { host: "127.0.0.1", port: IMAP_PORT, tls: false },
        smtp: { host: "127.0.0.1", port: SMTP_PORT, tls: false },
      },
      mail: { lookback_days: 60, monitors: MONITORS },
    });
    // The first check reads the last 60 days now instead of in 5 minutes.
    await m.api.post(`/api/connections/${c.id}/check`);
    seed.log(`${m.name}: ${m.email} on the fake mail server (connection ${c.id.slice(0, 8)})`);
  }
}
