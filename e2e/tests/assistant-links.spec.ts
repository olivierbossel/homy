import http from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page, test } from "@playwright/test";
import { api, household, signedIn } from "./helpers";

/**
 * A fake Ollama that first calls `tool` with `args`, then answers `reply` once the tool result is
 * back. Closed after the test.
 */
async function toolModel(tool: string, args: Record<string, unknown>, reply: string) {
  const server = http.createServer((req, res) => {
    let body = "";
    req.on("data", (c) => {
      body += c;
    });
    req.on("end", () => {
      if (req.method !== "POST" || req.url !== "/api/chat") {
        res.writeHead(404).end();
        return;
      }
      const messages = JSON.parse(body).messages as { role: string }[];
      const afterTool = messages.at(-1)?.role === "tool";
      const message = afterTool
        ? { role: "assistant", content: reply }
        : {
            role: "assistant",
            content: "",
            tool_calls: [{ function: { name: tool, arguments: args } }],
          };
      res.writeHead(200, { "content-type": "application/json" });
      res.end(
        JSON.stringify({ message, done_reason: "stop", prompt_eval_count: 10, eval_count: 5 }),
      );
    });
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address() as AddressInfo;
  return { url: `http://127.0.0.1:${port}`, close: () => server.close() };
}

async function useModel(token: string, url: string) {
  const r = await api("PUT", "/api/ai/settings", token, {
    provider: "ollama",
    ollama_url: url,
    model: "test",
  });
  expect(r.status, JSON.stringify(r.json)).toBe(200);
}

async function ask(page: Page, question: string) {
  await page.getByRole("button", { name: "Ask Homy anything…" }).click();
  await page.getByRole("dialog").getByRole("combobox").fill(question);
  await page.getByRole("option", { name: `Ask Homy “${question}”` }).click();
  const sheet = page.getByRole("dialog", { name: "Ask Homy" });
  await expect(sheet).toBeVisible();
  return sheet;
}

const inDays = (n: number) => {
  const d = new Date();
  d.setDate(d.getDate() + n);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

test("a chip under the answer opens the bill the assistant found", async ({ browser }) => {
  const model = await toolModel("list_bills", {}, "Swisscom is due soon.");
  try {
    const { owner } = await household();
    await api("POST", "/api/invoices", owner.token, {
      payee: "Swisscom",
      amount_minor: 8950,
      currency: "CHF",
      due_date: inDays(4),
    });
    await useModel(owner.token, model.url);

    const page = await signedIn(browser, owner);
    await page.goto("/");
    const sheet = await ask(page, "What do I have to pay?");
    await expect(sheet.getByText("Swisscom is due soon.")).toBeVisible();
    const chips = sheet.getByRole("list", { name: "Open what Homy found" });
    await chips.getByRole("button", { name: "Swisscom" }).click();

    await expect(page).toHaveURL(/\/invoices$/);
    const bill = page.getByRole("dialog", { name: "Swisscom" });
    await expect(bill).toBeVisible();
    await expect(bill.getByText("CHF 89.50")).toBeVisible();
    // Closing it does not reopen it.
    await page.keyboard.press("Escape");
    await expect(bill).toHaveCount(0);
  } finally {
    model.close();
  }
});

test("an event chip opens the calendar on that event", async ({ browser }) => {
  const day = inDays(2);
  const model = await toolModel(
    "calendar",
    { from: inDays(0), to: inDays(6) },
    "You have the dentist.",
  );
  try {
    const { owner } = await household();
    const ev = await api("POST", "/api/events", owner.token, {
      title: "Dentist",
      starts_at: `${day}T08:00:00Z`,
      ends_at: `${day}T09:00:00Z`,
      all_day: false,
    });
    expect(ev.status).toBe(201);
    await useModel(owner.token, model.url);

    const page = await signedIn(browser, owner);
    await page.goto("/");
    const sheet = await ask(page, "What's on this week?");
    await expect(sheet.getByText("You have the dentist.")).toBeVisible();
    await sheet
      .getByRole("list", { name: "Open what Homy found" })
      .getByRole("button", { name: "Dentist" })
      .click();
    await expect(page).toHaveURL(/\/calendar$/);
    await expect(page.getByRole("dialog", { name: "Dentist" })).toBeVisible();
  } finally {
    model.close();
  }
});
