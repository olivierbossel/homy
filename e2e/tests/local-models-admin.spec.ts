import { ADMIN_EMAIL, admin, aiUse, api, household, signedIn } from "./helpers";
import { expect, test } from "./test";

// The models on this server are the installation's: runs in the admin project, one at a time. The
// models answer through `scripts/fakes/llama-server.mjs`.
test.describe.configure({ mode: "serial" });

const WRITERS = ["tiny-writer", "good-writer", "slow-writer"];
let token: string;
const ida = () => ({ token, id: "", email: ADMIN_EMAIL, name: "Ida Admin" });

/** No language model on the server, and nothing that uses one. */
async function reset() {
  for (const [capability, source] of [
    ["chat", "off"],
    ["document_reading", "simple"],
    ["sorting", "simple"],
    ["photo_captions", "simple"],
  ])
    await api("PUT", `/api/ai/capabilities/${capability}`, token, { source });
  for (const id of WRITERS) await api("DELETE", `/api/instance/models/${id}`, token);
}

test.beforeAll(async () => {
  token = await admin();
});
test.beforeEach(reset);
test.afterAll(reset);

test("the owner picks the model that suits the server, with the keyboard, and it answers", async ({
  browser,
}) => {
  const page = await signedIn(browser, ida());
  await page.goto("/household/ai");
  const chat = aiUse(page, "Assistant");
  await expect(chat.place("Off")).toBeChecked();
  await chat.place("On this server").focus();
  await page.keyboard.press("Enter");

  const picker = page.getByRole("dialog", { name: "Model · Assistant" });
  await expect(picker).toContainText(/\d+ GB of memory/);
  const model = (name: string) => picker.getByRole("radio", { name, exact: true });
  // The one for this server is first and already chosen; the one it can't hold says why.
  await expect(picker.getByRole("radio").first()).toHaveAccessibleName("Good writer");
  await expect(model("Good writer")).toBeChecked();
  await expect(model("Good writer")).toContainText("Recommended for this server");
  await expect(model("Tiny writer")).toContainText("Runs well");
  await expect(model("Huge writer")).toBeDisabled();
  await expect(model("Huge writer")).toContainText("Needs a server with");

  // The arrows go through the models that can be picked.
  await model("Good writer").focus();
  await page.keyboard.press("ArrowDown");
  await expect(model("Tiny writer")).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(model("Good writer")).toBeFocused();

  // One model for everything, only when asked.
  const others = picker.getByRole("checkbox", { name: "Use it for the rest too" });
  await expect(others).not.toBeChecked();
  await others.focus();
  await page.keyboard.press("Space");
  await expect(others).toBeChecked();
  await picker.getByRole("button", { name: /^Download .* and use it$/ }).focus();
  await page.keyboard.press("Enter");
  await expect(picker).toBeHidden();

  for (const use of [
    "Assistant",
    "Reading bills and documents",
    "Sorting transactions",
    "Photo descriptions",
  ]) {
    await expect(aiUse(page, use).place("On this server"), use).toBeChecked();
    await expect(aiUse(page, use).row, use).toContainText("Good writer");
  }
  // Once it is here, Homy says how fast it reads.
  await expect(chat.row).toContainText(/Reads a bill in about .* on this server/, {
    timeout: 15_000,
  });

  await page.goto("/");
  await page.getByRole("button", { name: "Ask Homy anything…" }).click();
  await page.getByRole("dialog").getByRole("combobox").fill("SAY:Dinner is at seven.");
  await page.getByRole("option", { name: "Ask Homy “SAY:Dinner is at seven.”" }).click();
  const sheet = page.getByRole("dialog", { name: "Ask Homy" });
  await expect(sheet.getByText("Dinner is at seven.", { exact: true })).toBeVisible();
});

test("a download can be cancelled, and another model chosen", async ({ browser }) => {
  const page = await signedIn(browser, ida());
  await page.goto("/household/ai");
  const reading = aiUse(page, "Reading bills and documents");
  await reading.place("On this server").click();
  const picker = page.getByRole("dialog", { name: "Model · Reading bills and documents" });
  await picker.getByRole("radio", { name: "Slow writer" }).click();
  await picker.getByRole("button", { name: /^Download/ }).click();
  await expect(reading.row).toContainText(/Slow writer.*\d+/);
  await reading.row.getByRole("button", { name: "Cancel the download" }).click();
  await expect(page.getByText("Download cancelled")).toBeVisible();
  await expect(reading.row.getByRole("button", { name: "Cancel the download" })).toHaveCount(0);

  await reading.place("On this server").click();
  await picker.getByRole("radio", { name: "Tiny writer" }).click();
  await picker.getByRole("button", { name: /^Download/ }).click();
  await expect(reading.row).toContainText("Tiny writer");

  // Two uses with two models take turns in memory, and the page says so.
  const sorting = aiUse(page, "Sorting transactions");
  await sorting.place("On this server").click();
  const other = page.getByRole("dialog", { name: "Model · Sorting transactions" });
  await other.getByRole("radio", { name: "Good writer" }).click();
  await other.getByRole("button", { name: /and use it$|^Use it$/ }).click();
  await expect(sorting.row).toContainText("each time they take turns");
});

test("an owner who isn't the installation admin chooses among the models already here", async ({
  browser,
}) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/household/ai");
  const chat = aiUse(page, "Assistant");
  await chat.place("On this server").click();
  const picker = page.getByRole("dialog", { name: "Model · Assistant" });
  await expect(picker.getByRole("radio", { name: "Good writer" })).toBeDisabled();
  await expect(picker).toContainText("The installation admin can download one.");
  await expect(picker.getByRole("button", { name: "Use it" })).toBeDisabled();

  await api("PUT", "/api/instance/models/tiny-writer", token);
  await expect
    .poll(async () => {
      const { json } = await api("GET", "/api/instance/models", token);
      return json.models.find((m: { id: string }) => m.id === "tiny-writer").status;
    })
    .toBe("ready");
  await page.reload();
  await chat.place("On this server").click();
  await picker.getByRole("radio", { name: "Tiny writer" }).click();
  await picker.getByRole("button", { name: "Use it" }).click();
  await expect(chat.row).toContainText("Tiny writer");
});
