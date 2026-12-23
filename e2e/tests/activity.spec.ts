import http from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page, test } from "@playwright/test";
import { api, household, type Member, png, signedIn, upload, useOllama } from "./helpers";

const open: { close: () => void }[] = [];
test.afterEach(() => {
  for (const server of open.splice(0)) server.close();
});

/** An AI provider that is down: every request answers 500. Closed after the test. */
async function brokenProvider() {
  const server = http.createServer((req, res) => {
    req.resume();
    req.on("end", () => res.writeHead(500).end("down"));
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  open.push(server);
  return { url: `http://127.0.0.1:${port}` };
}

/** A scan sent to the Inbox while the AI provider is down: reading it fails on every attempt. */
async function failingScan(member: Member, url: string, name: string) {
  await useOllama(member.token, url);
  const r = await upload("/api/inbox", member.token, {
    name,
    type: "image/png",
    bytes: png(60, 40),
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

async function failures(member: Member) {
  return (await api("GET", "/api/activity/badge", member.token)).json.failed as number;
}

async function openActivity(page: Page) {
  await page.goto("/household/activity");
  await expect(page.getByRole("heading", { name: "Background activity" })).toBeVisible();
}

test("the owner sees a failed job, retries it, then dismisses it", async ({ browser }) => {
  test.setTimeout(120_000);
  const provider = await brokenProvider();
  const { owner } = await household();
  await failingScan(owner, provider.url, "broken.png");
  // Five attempts, 1 s apart then longer: about 15 s.
  await expect.poll(() => failures(owner), { timeout: 40_000 }).toBe(1);

  const page = await signedIn(browser, owner);
  await page.goto("/");
  const alert = page.getByRole("link", { name: "1 background job failed" });
  await expect(alert).toBeVisible();
  await alert.click();
  await expect(page.getByRole("heading", { name: "Background activity" })).toBeVisible();
  await expect(page.getByText("Reading scans and files").first()).toBeVisible();

  const list = page.getByRole("list", { name: "Failures" });
  await expect(list.getByText("broken.png")).toBeVisible();
  await expect(list.getByText("Attempt 5 of 5")).toBeVisible();

  await list.getByRole("button", { name: "Retry: Reading scans and files" }).click();
  await expect(page.getByText("Queued again")).toBeVisible();
  await expect(page.getByText("No failures.")).toBeVisible();
  await expect.poll(() => failures(owner), { timeout: 40_000 }).toBe(1);

  // A right click on the failure offers the same actions.
  await page.reload();
  await list.getByText("broken.png").click({ button: "right" });
  await expect(page.getByRole("menuitem", { name: "Copy the error" })).toBeVisible();
  await page.getByRole("menuitem", { name: "Dismiss" }).click();
  await expect(page.getByText("No failures.")).toBeVisible();
  await expect(page.getByRole("link", { name: /background job failed/ })).toHaveCount(0);
  await expect(
    page.getByRole("list", { name: "Last 7 days" }).getByText("broken.png").first(),
  ).toBeVisible();
});

test("the owner pauses background work and resumes it", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await openActivity(page);
  await page.getByRole("switch", { name: "Pause background work" }).click();
  await expect(page.getByRole("status").filter({ hasText: "paused since" })).toBeVisible();

  const r = await upload("/api/photos", owner.token, {
    name: "waiting.png",
    type: "image/png",
    bytes: png(40, 30),
  });
  expect(r.status).toBe(201);
  const now = page.getByRole("list", { name: "Now" });
  await expect(now.getByText("waiting.png")).toBeVisible({ timeout: 20_000 });
  await expect(now.getByRole("img", { name: "Waiting" }).first()).toBeVisible();

  await page.getByRole("switch", { name: "Pause background work" }).click();
  await expect(page.getByText("Nothing running or waiting.")).toBeVisible({ timeout: 25_000 });
  await page.reload();
  await expect(
    page.getByRole("list", { name: "Last 7 days" }).getByText("waiting.png").first(),
  ).toBeVisible();
});

test("members have no Activity tab and no alert", async ({ browser }) => {
  test.setTimeout(90_000);
  const provider = await brokenProvider();
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  await failingScan(owner, provider.url, "broken.png");
  await expect.poll(() => failures(owner), { timeout: 40_000 }).toBe(1);

  const [ana] = members;
  expect(await failures(ana)).toBe(0);
  expect((await api("GET", "/api/activity", ana.token)).status).toBe(403);
  const page = await signedIn(browser, ana);
  await page.goto("/household");
  const nav = page.getByRole("navigation", { name: "Household settings" });
  await expect(nav.getByRole("link", { name: "General" })).toBeVisible();
  await expect(nav.getByRole("link", { name: "Activity" })).toHaveCount(0);
  await expect(page.getByRole("link", { name: /background job failed/ })).toHaveCount(0);
});
