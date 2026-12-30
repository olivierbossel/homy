import http from "node:http";
import type { AddressInfo } from "node:net";
import { expect, type Page } from "./test";

/**
 * A fake Ollama that first calls `tool` with `args`, then answers `reply` once the tool result is
 * back. Closed after the test.
 */
export async function toolModel(tool: string, args: Record<string, unknown>, reply: string) {
  /** What Homy sent back from the tool. */
  const results: string[] = [];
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
      const messages = JSON.parse(body).messages as { role: string; content?: string }[];
      const afterTool = messages.at(-1)?.role === "tool";
      if (afterTool) results.push(messages.at(-1)?.content ?? "");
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
  return { results, url: `http://127.0.0.1:${port}`, close: () => server.close() };
}

/** Asks the assistant from the page that is open; the answer comes in what this returns. */
export async function ask(page: Page, question: string) {
  await page.getByRole("button", { name: "Ask Homy anything…" }).click();
  await page.getByRole("dialog").getByRole("combobox").fill(question);
  await page.getByRole("option", { name: `Ask Homy “${question}”` }).click();
  const sheet = page.getByRole("dialog", { name: "Ask Homy" });
  await expect(sheet).toBeVisible();
  return sheet;
}
