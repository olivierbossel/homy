import http from "node:http";
import type { AddressInfo } from "node:net";
import { api, household, type Member, png, signedIn, upload, useOllama } from "./helpers";
import { expect, type Page, test } from "./test";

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

/** Send a scan to the Inbox, read by the AI provider at `url`. */
async function sendScan(member: Member, url: string, name: string) {
  await useOllama(member.token, url);
  const r = await upload("/api/inbox", member.token, {
    name,
    type: "image/png",
    bytes: png(60, 40),
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

/** An AI provider that takes a request and never answers: reading a scan goes on for ever. */
async function silentProvider() {
  const server = http.createServer((req) => req.resume());
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  open.push({
    close: () => {
      server.closeAllConnections();
      server.close();
    },
  });
  return { url: `http://127.0.0.1:${port}` };
}

async function failures(member: Member) {
  return (await api("GET", "/api/activity/badge", member.token)).json.failed as number;
}

async function openJobs(page: Page) {
  await page.goto("/jobs");
  await expect(page.getByRole("heading", { level: 1, name: "Jobs" })).toBeVisible();
}

const list = (page: Page, name: string) => page.getByRole("list", { name, exact: true });

async function addPhoto(member: Member, name: string) {
  const r = await upload("/api/photos", member.token, {
    name,
    type: "image/png",
    bytes: png(40, 30),
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
}

test("the owner sees a failed job, retries it, then dismisses it", async ({ browser }) => {
  test.setTimeout(120_000);
  const provider = await brokenProvider();
  const { owner } = await household();
  await sendScan(owner, provider.url, "broken.png");
  // Five attempts, 1 s apart then longer: about 15 s.
  await expect.poll(() => failures(owner), { timeout: 40_000 }).toBe(1);

  const page = await signedIn(browser, owner);
  await page.goto("/");
  await page.getByRole("link", { name: "Jobs: 1 job failed" }).click();
  await expect(page).toHaveURL(/\/jobs$/);

  const failed = list(page, "Failures");
  await expect(failed.getByText("broken.png")).toBeVisible();
  await expect(failed.getByText("Attempt 5 of 5")).toBeVisible();

  await failed.getByRole("button", { name: "Retry: Reading a scan · broken.png" }).click();
  await expect(page.getByText("Queued again")).toBeVisible();
  await expect(page.getByText("No failures.")).toBeVisible();
  await expect.poll(() => failures(owner), { timeout: 40_000 }).toBe(1);

  // A right click on the failure offers the same actions.
  await page.reload();
  await failed.getByText("broken.png").click({ button: "right" });
  await expect(page.getByRole("menuitem", { name: "Copy the error" })).toBeVisible();
  await page.getByRole("menuitem", { name: "Dismiss" }).click();
  await expect(page.getByText("No failures.")).toBeVisible();
  await expect(page.getByRole("link", { name: /job failed/ })).toHaveCount(0);
  await expect(list(page, "Last 7 days").getByText("broken.png").first()).toBeVisible();
});

test("the sidebar shows a running job, which the owner stops and runs again", async ({
  browser,
}) => {
  test.setTimeout(90_000);
  const provider = await silentProvider();
  const { owner } = await household();
  await sendScan(owner, provider.url, "endless.png");
  const page = await signedIn(browser, owner);
  await page.goto("/");
  await page.getByRole("link", { name: "Jobs: Reading a scan" }).click({ timeout: 30_000 });

  const running = list(page, "Running");
  await expect(running.getByText("endless.png")).toBeVisible();
  // One scan can't be paused halfway, only stopped.
  await expect(running.getByRole("button", { name: /^Pause/ })).toHaveCount(0);
  const stop = running.getByRole("button", { name: "Stop: Reading a scan · endless.png" });
  await stop.click();
  const dialog = page.getByRole("dialog", { name: "Stop “Reading a scan”?" });
  await dialog.getByRole("button", { name: "Keep it" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(running.getByText("endless.png")).toBeVisible();

  await running.getByText("endless.png").click({ button: "right" });
  await page.getByRole("menuitem", { name: "Stop" }).click();
  await dialog.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(page.getByText("Nothing running.")).toBeVisible({ timeout: 15_000 });
  const past = list(page, "Last 7 days");
  await expect(past.getByRole("img", { name: "Stopped" })).toBeVisible();
  // It isn't a failure, and the scan isn't stuck on "being read".
  expect(await failures(owner)).toBe(0);
  const { json } = await api("GET", "/api/inbox", owner.token);
  expect(json.items[0]).toMatchObject({ status: "failed", error: "Stopped" });

  await past.getByRole("button", { name: "Retry: Reading a scan · endless.png" }).click();
  await expect(running.getByText("endless.png")).toBeVisible({ timeout: 20_000 });
});

test("the owner pauses everything and resumes it", async ({ browser }) => {
  test.setTimeout(60_000);
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await openJobs(page);
  await page.getByRole("button", { name: "Pause everything" }).click();
  await expect(page.getByText(/^Paused since/)).toBeVisible();

  await addPhoto(owner, "waiting.png");
  const waiting = list(page, "Waiting");
  await expect(waiting.getByText("waiting.png")).toBeVisible({ timeout: 20_000 });
  await expect(page.getByRole("link", { name: "Jobs: Jobs paused" })).toBeVisible({
    timeout: 25_000,
  });

  await page.getByRole("button", { name: "Resume", exact: true }).click();
  await expect(page.getByText("Nothing waiting.")).toBeVisible({ timeout: 25_000 });
  await page.reload();
  await expect(list(page, "Last 7 days").getByText("waiting.png").first()).toBeVisible();
});

test("a kind of work is paused, turned off and catches up, with the keyboard", async ({
  browser,
}) => {
  test.setTimeout(90_000);
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/");
  await expect(page.locator("main")).not.toBeEmpty();
  await page.keyboard.press("g");
  await page.keyboard.press("j");
  await expect(page).toHaveURL(/\/jobs$/);

  const work = list(page, "Kinds of work");
  await work.getByRole("button", { name: "Pause: Photo thumbnails" }).focus();
  await page.keyboard.press("Enter");
  await expect(work.getByRole("button", { name: "Resume: Photo thumbnails" })).toBeVisible();
  // Thumbnails can't be turned off, analysis can.
  await expect(work.getByRole("switch", { name: "Photo thumbnails" })).toHaveCount(0);
  const analysis = work.getByRole("switch", { name: "Photo analysis and faces" });
  await analysis.focus();
  await page.keyboard.press("Space");
  await expect(page.getByText("“Photo analysis and faces” is off")).toBeVisible();
  await expect(analysis).not.toBeChecked();

  // The photo's thumbnail waits. One job is held on its own too, then let go.
  await addPhoto(owner, "held.png");
  const waiting = list(page, "Waiting");
  const job = "Photo thumbnail · held.png";
  await waiting.getByRole("button", { name: `Pause: ${job}` }).focus({ timeout: 20_000 });
  await page.keyboard.press("Enter");
  await expect(waiting.getByRole("img", { name: "Paused" })).toBeVisible();
  await waiting.getByRole("button", { name: `Resume: ${job}` }).focus();
  await page.keyboard.press("Enter");
  await expect(waiting.getByRole("img", { name: "Waiting" })).toBeVisible();

  await work.getByRole("button", { name: "Resume: Photo thumbnails" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Nothing waiting.")).toBeVisible({ timeout: 25_000 });
  const kinds = async () =>
    (await api("GET", "/api/activity/jobs?list=history", owner.token)).json.map(
      (j: { kind: string }) => j.kind,
    );
  // It may still run: it is in the history once done, and no analysis follows it.
  await expect.poll(kinds, { timeout: 25_000 }).toEqual(["photo.thumbnail"]);

  await analysis.focus();
  await page.keyboard.press("Space");
  await expect(page.getByText("“Photo analysis and faces” is on and catches up")).toBeVisible();
  await expect.poll(kinds, { timeout: 30_000 }).toContain("photos.analyze");
});

test("calendar and address book syncs can be turned off", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await openJobs(page);
  const work = list(page, "Kinds of work");
  for (const name of ["External calendars", "External address books"]) {
    const on = work.getByRole("switch", { name });
    await expect(on).toBeChecked();
    // The switch comes first, and stays in place when the pause goes.
    const pause = work.getByRole("button", { name: `Pause: ${name}` });
    const place = await on.boundingBox();
    expect(place?.x).toBeLessThan((await pause.boundingBox())?.x ?? 0);
    await on.click();
    await expect(page.getByText(`“${name}” is off`)).toBeVisible();
    await expect(pause).toHaveCount(0);
    expect((await on.boundingBox())?.x).toBe(place?.x);
    await page.reload();
    await expect(on).not.toBeChecked();
  }
});

test("members follow the jobs and control nothing", async ({ browser }) => {
  test.setTimeout(120_000);
  const provider = await brokenProvider();
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  await sendScan(owner, provider.url, "broken.png");
  await expect.poll(() => failures(owner), { timeout: 40_000 }).toBe(1);
  await api("PUT", "/api/activity/pause", owner.token, { paused: true });
  await sendScan(owner, provider.url, "private.png");

  const [ana] = members;
  expect(await failures(ana)).toBe(0);
  const page = await signedIn(browser, ana);
  await page.goto("/");
  await page.getByRole("link", { name: "Jobs: Jobs paused" }).click();
  await expect(page.getByText(/by the owner or an admin/)).toBeVisible();
  // The owner's scan has no name here.
  await expect(list(page, "Waiting").getByText("A private item")).toBeVisible();
  await expect(page.getByText("private.png")).toHaveCount(0);
  const main = page.locator("main");
  await expect(main.getByRole("heading", { name: "Failures" })).toHaveCount(0);
  await expect(main.getByRole("heading", { name: "Kinds of work" })).toHaveCount(0);
  await expect(main.getByRole("button", { name: /Pause|Resume|Stop|Retry/ })).toHaveCount(0);
  // Where the page used to be.
  await page.goto("/household/activity");
  await expect(page).toHaveURL(/\/jobs$/);
});

test("the phone's header opens a running job @mobile", async ({ browser }) => {
  test.setTimeout(60_000);
  const provider = await silentProvider();
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/");
  // Nothing runs: only the More sheet has the link.
  const link = page.getByRole("link", { name: "Jobs: Reading a scan" });
  await sendScan(owner, provider.url, "endless.png");
  await page.reload();
  await link.first().click({ timeout: 30_000 });
  await expect(list(page, "Running").getByText("endless.png")).toBeVisible();
});
