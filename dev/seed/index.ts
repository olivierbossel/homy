// The development data, step by step. `pnpm dev:seed` runs `seed()` on a fresh `homy_dev`.
// A new app adds its step here (see dev/README.md).
import calendar from "./apps/calendar.ts";
import chores from "./apps/chores.ts";
import contacts from "./apps/contacts.ts";
import documents from "./apps/documents.ts";
import money from "./apps/money.ts";
import photos from "./apps/photos.ts";
import rewards from "./apps/rewards.ts";
import shopping from "./apps/shopping.ts";
import todo from "./apps/todo.ts";
import type { Seed, Step } from "./context.ts";
import channels from "./core/channels.ts";
import connections from "./core/connections.ts";
import external from "./core/external.ts";
import files from "./core/files.ts";
import inbox from "./core/inbox.ts";
import reports from "./core/reports.ts";
import storage from "./core/storage.ts";
import { household } from "./household.ts";
import { setApiBase } from "./lib/api.ts";
import { setAnchor } from "./lib/dates.ts";
import { ORDER } from "./users.ts";

const STEPS: [string, Step][] = [
  ["Contacts", contacts],
  ["Calendar", calendar],
  ["Money", money],
  ["Documents", documents],
  ["Photos", photos],
  ["Shopping", shopping],
  ["Todo", todo],
  ["Chores", chores],
  ["Rewards", rewards],
  ["Inbox", inbox],
  ["Files", files],
  ["Added apps", external],
  ["Storage", storage],
  ["Connected accounts (fake mail)", connections],
  ["Channels (fake Telegram and WhatsApp)", channels],
  ["Problem reports", reports],
];

/** Waits until no member has a queued or running background job (mail sync, photo analysis…). */
async function settle(seed: Seed, timeoutMs = 5 * 60_000) {
  const end = Date.now() + timeoutMs;
  for (;;) {
    let busy = 0;
    for (const u of Object.values(seed.users)) {
      const jobs = await u.api
        .get<{ status: string }[]>("/api/activity/jobs")
        .catch(() => [] as { status: string }[]);
      busy += jobs.filter((j) => j.status === "queued" || j.status === "running").length;
    }
    if (!busy) return;
    if (Date.now() > end) {
      seed.warn(`${busy} background jobs still running; they finish on their own.`);
      return;
    }
    await new Promise((r) => setTimeout(r, 2000));
  }
}

export async function seed(opts: { apiUrl: string; seededAt: Date }) {
  setApiBase(opts.apiUrl);
  setAnchor(opts.seededAt);
  const log = (m: string) => console.log(`    ${m}`);
  const warn = (m: string) => console.warn(`    ! ${m}`);
  console.log("\n▸ Household");
  const s = await household(log, warn);
  for (const [name, step] of STEPS) {
    console.log(`▸ ${name}`);
    await step(s);
  }
  console.log("▸ Waiting for background jobs (mail, photos, documents)…");
  await settle(s);

  console.log("\nDevelopment accounts (household Bossel):");
  for (const key of ORDER) {
    const u = s.users[key];
    console.log(
      `  ${u.name.padEnd(18)} ${u.email.padEnd(28)} ${u.password.padEnd(10)} ${u.profile === "child" ? "child" : u.role}`,
    );
  }
}
