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

test("Models says what suits the server, and compares, with the keyboard", async ({ browser }) => {
  const page = await signedIn(browser, ida());
  await page.goto("/admin?tab=models");
  const server = page.getByRole("region", { name: "This server" });
  await expect(server).toContainText(/\d+ GB of memory/);
  await expect(server).toContainText("free on disk");
  await expect(server).toContainText("Good writer suits this server");
  await expect(server).toContainText("You only need it to use the assistant");

  // By use, with what is left to do.
  const group = (name: string) => page.getByRole("region", { name, exact: true });
  await expect(group("Document search")).toContainText("Ready, nothing to do");
  await expect(group("Document search")).toContainText("Homy's default");
  await expect(group("Language models")).toContainText("Optional");
  const writer = group("Language models").getByRole("listitem");
  await expect(writer.first()).toContainText("Good writer");
  await expect(writer.first()).toContainText("Recommended for this server");
  await expect(writer.first()).toContainText("Reading bills Excellent");
  // One tested model or none: nothing to compare.
  await expect(group("Document search").getByRole("button", { name: /^Compare/ })).toHaveCount(0);

  const open = page.getByRole("button", { name: "Compare: Language models" });
  await open.focus();
  await page.keyboard.press("Enter");
  const table = page.getByRole("dialog", { name: "Compare · Language models" });
  await expect(table.getByRole("row", { name: /^Reading bills/ })).toContainText("27 of 28");
  await expect(table.getByRole("row", { name: /^Reading bills/ })).toContainText("Fair 18 of 28");
  await expect(table.getByRole("row", { name: /^Translation/ })).toContainText("Not tested");
  await expect(table.getByRole("row", { name: /^Time to read a bill/ })).toContainText(
    "12–16 s on the test machine",
  );
  await page.keyboard.press("Escape");
  await expect(table).toBeHidden();
  await expect(open).toBeFocused();

  // The advice's own button downloads it; then there is nothing left to do.
  await server.getByRole("button", { name: /^Download Good writer/ }).focus();
  await page.keyboard.press("Enter");
  await expect(server).toContainText("Good writer is here", { timeout: 15_000 });
  await expect(server.getByRole("button")).toHaveCount(0);
  await expect(group("Language models")).toContainText("Ready, nothing to do");
});

test("Settings names the model that suits the server, and rates each use", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/household/ai");
  const advice = page.locator("section").filter({ hasText: "Good writer suits this server" });
  await expect(advice).toContainText("Assistant");
  await expect(advice).toContainText("The installation admin has to download it first.");
  await advice.getByRole("button", { name: "Choose a model" }).focus();
  await page.keyboard.press("Enter");
  const assistant = page.getByRole("dialog", { name: "Model · Assistant" });
  await expect(assistant.getByRole("radio", { name: "Good writer" })).toContainText(
    "Assistant Excellent",
  );
  // The numbers open above the choice, and Escape comes back to it.
  await assistant.getByRole("button", { name: "Compare: Language models" }).click();
  await expect(page.getByRole("dialog", { name: "Compare · Language models" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(assistant).toBeVisible();
  await page.keyboard.press("Escape");

  // A use Homy never scored doesn't borrow a score.
  await aiUse(page, "Photo descriptions").place("On this server").click();
  await expect(
    page.getByRole("dialog", { name: "Model · Photo descriptions" }).getByRole("radio").first(),
  ).toContainText("Homy hasn't scored this use.");
});

test("the owner chooses between two face models with the keyboard", async ({ browser }) => {
  for (const id of ["tiny-faces", "test-faces"])
    await api("PUT", `/api/instance/models/${id}`, token);
  const { owner } = await household();
  await expect
    .poll(async () => {
      const { json } = await api("GET", "/api/instance/models", token);
      return json.models
        .filter((m: { id: string }) => m.id.endsWith("-faces"))
        .every((m: { status: string }) => m.status === "ready");
    })
    .toBe(true);
  await api("PUT", "/api/ai/capabilities/faces", owner.token, {
    source: "local",
    model_id: "tiny-faces",
  });
  const page = await signedIn(browser, owner);
  await page.goto("/household/ai");
  const faces = aiUse(page, "Faces");
  await faces.model.focus();
  await page.keyboard.press("Enter");
  const picker = page.getByRole("dialog", { name: "Model · Faces" });
  await expect(picker.getByRole("radio", { name: "Tiny faces" })).toContainText(
    "Recognising a person Good",
  );
  await expect(picker.getByRole("radio", { name: "Tiny faces" })).toContainText(
    "Non-commercial use only",
  );
  // Memory and "the rest too" are about language models.
  await expect(picker.getByRole("checkbox")).toHaveCount(0);
  const test = picker.getByRole("radio", { name: "Test faces" });
  await picker.getByRole("radio", { name: "Tiny faces" }).focus();
  await page.keyboard.press("ArrowDown");
  await expect(test).toBeFocused();
  await page.keyboard.press("Enter");
  await picker.getByRole("button", { name: "Use it", exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(faces.row).toContainText("Test faces");
});
