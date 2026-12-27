import http from "node:http";
import type { AddressInfo } from "node:net";
import { ADMIN_EMAIL, admin, api, household, png, signedIn, upload, useOllama } from "./helpers";
import { expect, test } from "./test";

// Runs in the admin project: issues belong to the whole installation.
test.describe.configure({ mode: "serial" });

/** Reading a scan with an AI provider that answers 500 fails for good after five attempts. */
async function breakSomething(token: string) {
  const server = http.createServer((req, res) => {
    req.resume();
    req.on("end", () => res.writeHead(500).end("down"));
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  await useOllama(token, `http://127.0.0.1:${port}`);
  const scan = { name: "broken.png", type: "image/png", bytes: png(60, 40) };
  expect((await upload("/api/inbox", token, scan)).status).toBe(201);
  await expect
    .poll(async () => (await api("GET", "/api/logs/issues?status=open", token)).json.length, {
      timeout: 60_000,
    })
    .toBeGreaterThan(0);
  server.close();
}

test("an owner reads the problems; the admin leaves a note and marks one fixed", async ({
  browser,
}) => {
  test.setTimeout(150_000);
  const adminToken = await admin();
  // An earlier run may have left the same problem fixed or ignored.
  for (const i of (await api("GET", "/api/instance/issues", adminToken)).json)
    await api("PATCH", `/api/instance/issues/${i.id}`, adminToken, { status: "open" });
  const { owner } = await household();
  await breakSomething(owner.token);

  const mine = await signedIn(browser, owner);
  await mine.goto("/household/logs");
  const seen = mine.getByRole("list", { name: "Problems" }).getByRole("listitem");
  await expect(seen.first()).toContainText("job.failed");
  await seen.first().getByRole("button").first().click();
  const reading = mine.getByRole("dialog");
  await expect(reading.getByText("Latest times")).toBeVisible();
  await expect(reading.getByRole("button", { name: "Mark as fixed" })).toHaveCount(0);
  await expect(reading.getByLabel("Add a note")).toHaveCount(0);

  const me = { token: adminToken, id: "", email: ADMIN_EMAIL, name: "Ida Admin" };
  const page = await signedIn(browser, me);
  await page.goto("/");
  await page.getByRole("button", { name: "Ida Admin" }).click();
  await page.getByRole("menuitem", { name: /problems? to look at/ }).click();
  const list = page.getByRole("list", { name: "Problems" });
  const id = (await api("GET", "/api/logs/issues?status=open", owner.token)).json[0].id;
  const row = list.getByRole("listitem").filter({ hasText: "job.failed" }).first();

  // With the keyboard: open it, leave a note, close it.
  await row.getByRole("button").first().focus();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog");
  const note = `The AI server was down ${Date.now()}`;
  await dialog.getByLabel("Add a note").fill(note);
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(dialog.getByRole("list", { name: "Notes" })).toContainText(note);
  await dialog.getByRole("button", { name: "Mark as fixed" }).click();
  await expect(dialog.getByText(/Fixed in \d/)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();

  await page.getByRole("combobox", { name: "Show", exact: true }).click();
  await page.getByRole("option", { name: "Fixed", exact: true }).click();
  await row.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Open again" }).click();
  await expect
    .poll(
      async () => (await api("GET", `/api/instance/issues/${id}`, adminToken)).json.issue.status,
    )
    .toBe("open");
});
