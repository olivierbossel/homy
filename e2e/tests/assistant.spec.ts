import http from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page, test } from "@playwright/test";
import { household, signedIn, useOllama } from "./helpers";

/** Ask Homy from the floating bar and the ⌘K palette (desktop). */
async function ask(page: Page, question: string) {
  await page.getByRole("button", { name: "Ask Homy anything…" }).click();
  await page.getByRole("dialog").getByRole("combobox").fill(question);
  await page.getByRole("option", { name: `Ask Homy “${question}”` }).click();
  const sheet = page.getByRole("dialog", { name: "Ask Homy" });
  await expect(sheet).toBeVisible();
  return sheet;
}

/** A fake Ollama that answers every chat with `reply`; closed after the test. */
async function fakeOllama(reply: string) {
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

test("without an AI provider the assistant says so and leads to Settings → AI", async ({
  browser,
}) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/");
  const sheet = await ask(page, "What needs my attention this week?");

  // The question stays on screen, followed by the hint instead of a crash.
  await expect(sheet.getByText("What needs my attention this week?")).toBeVisible();
  await expect(sheet.getByText("Homy needs an AI provider before it can answer.")).toBeVisible();
  await sheet.getByRole("button", { name: "Set up AI" }).click();
  await expect(sheet).toBeHidden();
  await expect(page).toHaveURL(/\/settings\?tab=ai/);

  // Settings → AI: the assistant uses the server default (off here); the owner can add a provider.
  await expect(page.getByRole("tab", { name: "AI", exact: true })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(page.getByText("Server default: Off")).toBeVisible();
  const chat = page.getByRole("combobox", { name: "Assistant and reading" });
  await expect(chat).toBeEnabled();
  await chat.click();
  await expect(page.getByRole("option", { name: "Server default · Off" })).toBeVisible();
  await expect(page.getByRole("option", { name: "Off", exact: true })).toBeVisible();
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Add a provider" }).click();
  const dialog = page.getByRole("dialog", { name: "Add a provider" });
  await dialog.getByRole("combobox", { name: "Service" }).click();
  for (const name of [
    "Claude (Anthropic)",
    "OpenAI",
    "Ollama (your own hardware)",
    "OpenAI-compatible server",
  ])
    await expect(page.getByRole("option", { name, exact: true })).toBeVisible();
  await page.getByRole("option", { name: "Ollama (your own hardware)" }).click();
  await expect(dialog.getByLabel("Address")).toBeVisible();
  await expect(dialog.getByLabel("API key")).toHaveCount(0);
});

test("a member sees the AI settings but cannot change them", async ({ browser }) => {
  const { members } = await household([{ name: "Ana Keller" }]);
  const page = await signedIn(browser, members[0]);
  await page.goto("/settings?tab=ai");
  await expect(page.getByText("Only admins can change AI settings.")).toBeVisible();
  await expect(page.getByRole("combobox", { name: "Assistant and reading" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Add a provider" })).toHaveCount(0);
});

test("with a model set up, a question gets an answer", async ({ browser }) => {
  const ollama = await fakeOllama("Nothing is due this week. **Enjoy** the quiet.");
  try {
    const { owner } = await household();
    await useOllama(owner.token, ollama.url);

    const page = await signedIn(browser, owner);
    await page.goto("/");
    const sheet = await ask(page, "Anything due?");
    await expect(sheet.getByText("Nothing is due this week.", { exact: false })).toBeVisible();
    await expect(sheet.locator("strong", { hasText: "Enjoy" })).toBeVisible();
    await expect(sheet.getByText("Homy needs an AI provider")).toHaveCount(0);

    // A follow-up in the same conversation, from the sheet's own box.
    await sheet
      .getByRole("textbox", { name: "Ask about bills, the calendar, shopping…" })
      .fill("Thanks");
    await sheet.getByRole("button", { name: "Send" }).click();
    await expect(sheet.getByText("Thanks", { exact: true })).toBeVisible();
    await expect(sheet.getByText("Nothing is due this week.", { exact: false })).toHaveCount(2);

    // It is kept in the history.
    await sheet.getByRole("button", { name: "Earlier conversations" }).click();
    await expect(sheet.getByRole("listitem")).toHaveCount(1);
  } finally {
    ollama.close();
  }
});
