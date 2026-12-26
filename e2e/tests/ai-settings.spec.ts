import http from "node:http";
import type { AddressInfo } from "node:net";
import { aiUse, api, household, signedIn } from "./helpers";
import { expect, test } from "./test";

/** A fake Ollama that answers every chat with "OK"; closed after the test. */
async function fakeOllama() {
  const server = http.createServer((req, res) => {
    req.resume();
    req.on("end", () => {
      if (req.method !== "POST" || req.url !== "/api/chat") {
        res.writeHead(404).end();
        return;
      }
      res.writeHead(200, { "content-type": "application/json" });
      res.end(
        JSON.stringify({ message: { role: "assistant", content: "OK" }, done_reason: "stop" }),
      );
    });
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  return { url: `http://127.0.0.1:${port}`, close: () => server.close() };
}

test("the owner adds a provider, uses it for the assistant, then removes it", async ({
  browser,
}) => {
  const ollama = await fakeOllama();
  try {
    const { owner, members } = await household([{ name: "Ana Keller" }]);
    const page = await signedIn(browser, owner);
    await page.goto("/household/ai");
    await expect(page.getByText("No service added.", { exact: false })).toBeVisible();

    await page.getByRole("button", { name: "Add a provider", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: "Add a provider" });
    // Claude needs a key.
    await expect(dialog.getByLabel("API key")).toHaveAttribute("required", "");
    await dialog.getByRole("combobox", { name: "Service" }).click();
    await page.getByRole("option", { name: "Ollama (your own hardware)" }).click();
    await dialog.getByLabel("Name").fill("Basement GPU");
    await dialog.getByLabel("Model", { exact: true }).fill("test");
    await dialog.getByLabel("Address").fill(ollama.url);
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog).toBeHidden();
    // What it does from now on: words by itself, photos only when ticked. Nothing changes before.
    const uses = page.getByRole("dialog", { name: "Use Basement GPU for…" });
    await expect(uses.getByRole("checkbox", { name: "Assistant" })).toBeChecked();
    await expect(uses.getByRole("checkbox", { name: "Translation" })).toBeChecked();
    await expect(uses.getByRole("checkbox", { name: "Visual analysis" })).not.toBeChecked();
    await expect(uses.getByRole("checkbox", { name: "Faces" })).toHaveCount(0);
    await uses.getByRole("checkbox", { name: "Sorting transactions" }).click();
    await uses.getByRole("button", { name: "Use it for 3 things" }).click();
    await expect(uses).toBeHidden();
    await expect(page.getByText("Ollama (your own hardware) · test")).toBeVisible();

    await page.getByRole("button", { name: "Test Basement GPU" }).click();
    await expect(page.getByText(/Ollama · test answered in \d+ ms/)).toBeVisible();

    const chat = aiUse(page, "Assistant");
    await expect(chat.place("On this server")).toBeChecked();
    await expect(chat.row).toContainText("Basement GPU · test");
    await expect(chat.row).toContainText("Nothing leaves your home.");
    await expect(aiUse(page, "Sorting transactions").place("Without AI")).toBeChecked();
    await page.getByRole("button", { name: "Test · Assistant", exact: true }).click();
    await expect(page.getByText(/Ollama · test answered in \d+ ms/).first()).toBeVisible();

    // Faces never go online, and a service doesn't change that.
    const faces = aiUse(page, "Faces");
    await expect(faces.place("Off")).toBeVisible();
    await expect(faces.place("Without AI")).toBeVisible();
    await expect(faces.place("Online")).toHaveCount(0);

    // AI settings are not a plain member's: their household page has no AI section.
    const ana = await signedIn(browser, members[0]);
    await ana.goto("/household/ai");
    await expect(ana).toHaveURL(/\/household\/general$/);
    await expect(ana.getByRole("button", { name: "Test Basement GPU" })).toHaveCount(0);

    // Removing it leaves the assistant without a service.
    await page.getByRole("button", { name: "Remove Basement GPU" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Remove" }).click();
    await expect(page.getByText("Basement GPU was removed")).toBeVisible();
    await expect(chat.place("Off")).toBeChecked();
  } finally {
    ollama.close();
  }
});

test("everything has a category; an online service takes over only what is confirmed", async ({
  browser,
}) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/household/ai");
  for (const [use, place] of [
    ["Visual analysis", "On this server"],
    ["Photo descriptions", "Without AI"],
    ["Reading bills and documents", "Without AI"],
    ["Document search", "On this server"],
    ["Sorting transactions", "Without AI"],
    ["Assistant", "Off"],
  ])
    await expect(aiUse(page, use).place(place), use).toBeChecked();

  // Search by meaning needs no service: its model is here, and Ollama is no better.
  await expect(aiUse(page, "Document search").row).toContainText("Tiny text");

  // With the keyboard: online for bills asks for a service, Claude to start with.
  const reading = aiUse(page, "Reading bills and documents");
  await reading.place("Without AI").focus();
  await page.keyboard.press("ArrowRight");
  await expect(reading.place("On this server")).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(reading.place("Online")).toBeFocused();
  await page.keyboard.press("Enter");
  const dialog = page.getByRole("dialog", { name: "Add a provider" });
  await dialog.getByLabel("API key").fill("sk-ant-test");
  await page.keyboard.press("Enter");

  const uses = page.getByRole("dialog", { name: "Use Claude for…" });
  const check = (name: string) => uses.getByRole("checkbox", { name, exact: true });
  await expect(check("Reading bills and documents")).toBeChecked();
  await expect(check("Text in scans")).toBeChecked();
  await expect(check("Photo descriptions")).not.toBeChecked();
  await expect(check("Document search")).toHaveCount(0);
  await expect(uses.getByText(/bank statements are sent to Claude/)).toBeVisible();

  // Not now: nothing changes. Then only this one.
  await uses.getByRole("button", { name: "Not now" }).click();
  await expect(reading.place("Without AI")).toBeChecked();
  await reading.place("Online").click();
  await expect(reading.place("Online")).toBeChecked();
  await expect(reading.model).toContainText("claude-sonnet-5-6 · recommended");
  await expect(aiUse(page, "Assistant").place("Off")).toBeChecked();

  // The service's own model instead.
  await reading.model.click();
  await page.getByRole("option", { name: "Claude · claude-opus-5-5" }).click();
  await expect(reading.model).toContainText("claude-opus-5-5");
  await reading.place("Without AI").click();
  await expect(reading.place("Without AI")).toBeChecked();
  const saved = (await api("GET", "/api/ai/settings", owner.token)).json.capabilities;
  expect(saved.find((c: { capability: string }) => c.capability === "sorting").source).toBe(
    "simple",
  );
});

test("every choice fits a phone's screen @mobile", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.setViewportSize({ width: 360, height: 740 });
  await page.goto("/household/ai");
  const { place } = aiUse(page, "Visual analysis");
  await expect(place("Off")).toBeVisible();
  const box = await place("Off").boundingBox();
  expect((box?.x ?? 999) + (box?.width ?? 0)).toBeLessThanOrEqual(360);
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);
});
