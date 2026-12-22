import http from "node:http";
import type { AddressInfo } from "node:net";
import { expect, test } from "@playwright/test";
import { household, signedIn } from "./helpers";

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
    await page.goto("/settings?tab=ai");
    await expect(page.getByText("No provider yet.", { exact: false })).toBeVisible();

    await page.getByRole("button", { name: "Add a provider" }).click();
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
    await expect(page.getByText("Ollama (your own hardware) · test")).toBeVisible();

    await page.getByRole("button", { name: "Test Basement GPU" }).click();
    await expect(page.getByText(/Ollama · test answered in \d+ ms/)).toBeVisible();

    const chat = page.getByRole("combobox", { name: "Assistant and reading" });
    await chat.click();
    await page.getByRole("option", { name: "Basement GPU · test" }).click();
    await expect(chat).toContainText("Basement GPU · test");
    await page.getByRole("button", { name: "Test · Assistant and reading" }).click();
    await expect(page.getByText(/Ollama · test answered in \d+ ms/).first()).toBeVisible();

    // Faces never go to a provider: only Off and models on this server (other tests may have
    // downloaded the test face model).
    const faces = page.getByRole("combobox", { name: "Faces" });
    await faces.click();
    await expect(page.getByRole("option", { name: "Off" })).toBeVisible();
    await expect(page.getByRole("option", { name: /Ollama/ })).toHaveCount(0);
    for (const option of await page.getByRole("option").allTextContents())
      expect(option === "Off" || option.endsWith("on this server"), option).toBe(true);
    await page.keyboard.press("Escape");

    // A member sees the choices without being able to change them.
    const ana = await signedIn(browser, members[0]);
    await ana.goto("/settings?tab=ai");
    await expect(ana.getByRole("combobox", { name: "Assistant and reading" })).toContainText(
      "Basement GPU · test",
    );
    await expect(ana.getByRole("combobox", { name: "Assistant and reading" })).toBeDisabled();
    await expect(ana.getByRole("button", { name: "Test Basement GPU" })).toHaveCount(0);

    // Removing it puts the assistant back on the server default.
    await page.getByRole("button", { name: "Remove Basement GPU" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Remove" }).click();
    await expect(page.getByText("Basement GPU was removed")).toBeVisible();
    await expect(chat).toContainText("Server default · Off");
  } finally {
    ollama.close();
  }
});
