import { createHash } from "node:crypto";
import { smallControls } from "./comfort";
import { API_URL, api, household, PASSWORD, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

const VERIFIER = "an-e2e-verifier-that-is-long-enough-0123456789";
/** Where the agent waits for its code. Nothing answers there: the test reads the address. */
const BACK = "http://localhost:3118/callback";

const form = (path: string, fields: Record<string, string>) =>
  fetch(`${API_URL}${path}`, { method: "POST", body: new URLSearchParams(fields) });

/** An agent registers itself, like Claude does; returns its id and the page it opens. */
async function register(name: string) {
  const r = await api("POST", "/oauth/register", "", {
    client_name: name,
    redirect_uris: [BACK],
  });
  expect(r.status, JSON.stringify(r.json)).toBe(201);
  const id: string = r.json.client_id;
  const ask = new URLSearchParams({
    client_id: id,
    redirect_uri: BACK,
    response_type: "code",
    code_challenge: createHash("sha256").update(VERIFIER).digest("base64url"),
    code_challenge_method: "S256",
    state: "xyz",
  });
  return { id, page: `/authorize?${ask}` };
}

/** Do something that sends the browser back to the agent; returns what the agent got. */
async function backToAgent(page: Page, act: () => Promise<void>) {
  await page.route(`${BACK}**`, (r) => r.fulfill({ body: "back at the agent" }));
  await act();
  await page.waitForURL(`${BACK}**`);
  return new URL(page.url()).searchParams;
}

async function mcp(token: string, method: string) {
  const r = await fetch(`${API_URL}/mcp`, {
    method: "POST",
    headers: { "content-type": "application/json", authorization: `Bearer ${token}` },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params: {} }),
  });
  return { status: r.status, json: await r.json() };
}

test("a member allows an agent with the keyboard, then disconnects it", async ({ browser }) => {
  const { owner } = await household();
  const agent = await register("Claude");
  const page = await signedIn(browser, owner);
  await page.goto(agent.page);
  await expect(
    page.getByRole("heading", { name: "Allow Claude to use Homy as you?" }),
  ).toBeVisible();
  await expect(page.getByText("A program on this computer")).toBeVisible();
  const read = page.getByRole("switch", { name: "Look things up" });
  const write = page.getByRole("switch", { name: "Add and change things" });
  const logs = page.getByRole("switch", { name: "Read logs" });
  await expect(read).toBeChecked();
  await expect(write).not.toBeChecked();
  await expect(logs).not.toBeChecked();
  // Deleting is a choice of its own, once it may change things.
  const remove = page.getByRole("switch", { name: "Delete things" });
  await expect(remove).toBeDisabled();
  await write.focus();
  await page.keyboard.press("Space");
  await expect(remove).toBeEnabled();
  await expect(remove).not.toBeChecked();

  await logs.focus();
  await page.keyboard.press("Space");
  await expect(logs).toBeChecked();
  const got = await backToAgent(page, async () => {
    await page.getByRole("button", { name: "Allow", exact: true }).focus();
    await page.keyboard.press("Enter");
  });
  expect(got.get("state")).toBe("xyz");
  const t = await form("/oauth/token", {
    grant_type: "authorization_code",
    client_id: agent.id,
    code: got.get("code") ?? "",
    redirect_uri: BACK,
    code_verifier: VERIFIER,
  }).then((r) => r.json());
  const list = await mcp(t.access_token, "tools/list");
  const names = list.json.result.tools.map((x: { name: string }) => x.name);
  expect(names).toContain("logs_overview");
  expect(names).toContain("overview");
  expect(names).toContain("add_event");
  expect(names).toContain("operation_change");
  expect(names).not.toContain("delete_event");
  expect(names).not.toContain("operation_delete");

  await page.goto("/settings/tokens");
  const row = page
    .getByRole("list", { name: "Connected agents" })
    .getByRole("listitem")
    .filter({ hasText: "Claude" });
  await expect(row).toContainText("Look things up · Add and change things · Read logs");
  await row.click({ button: "right" });
  await expect(page.getByRole("menuitem", { name: "Disconnect" })).toBeVisible();
  await page.keyboard.press("Escape");
  await row.getByRole("button", { name: "Disconnect Claude" }).click();
  await expect(page.getByText("No agent is connected.")).toBeVisible();
  expect((await mcp(t.access_token, "ping")).status).toBe(401);
});

test("signing in first comes back to the agent's request @mobile", async ({ browser }) => {
  const { members } = await household([{ name: "Ana Keller" }]);
  const agent = await register("ChatGPT");
  const ctx = await browser.newContext();
  await ctx.addInitScript(() => localStorage.setItem("homy.language", "en"));
  const page = await ctx.newPage();
  await page.goto(agent.page);
  await page.getByLabel("Email").fill(members[0].email);
  await page.getByLabel("Password").fill(PASSWORD);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(
    page.getByRole("heading", { name: "Allow ChatGPT to use Homy as you?" }),
  ).toBeVisible();
  // Logs are for the owner.
  await expect(page.getByRole("switch", { name: "Add and change things" })).toBeVisible();
  await expect(page.getByRole("switch", { name: "Read logs" })).toHaveCount(0);
  expect(await smallControls(page)).toEqual([]);

  const got = await backToAgent(page, () =>
    page.getByRole("button", { name: "Don't allow" }).click(),
  );
  expect(got.get("error")).toBe("access_denied");
  expect(got.get("code")).toBeNull();
  expect((await api("GET", "/api/agents", members[0].token)).json).toEqual([]);
});

test("a broken request says so and offers nothing", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/authorize?client_id=nobody&redirect_uri=https://evil.example/");
  await expect(page.getByRole("heading", { name: "This agent can't connect" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Allow", exact: true })).toHaveCount(0);
});

test("the owner makes a token that reads logs", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const page = await signedIn(browser, owner);
  await page.goto("/settings/tokens");
  await page.getByLabel("Token name").fill("Debugger");
  await page.getByRole("switch", { name: "Can read logs" }).click();
  await page.getByRole("button", { name: "Create token" }).click();
  await expect(page.getByText("Copy this token now.")).toBeVisible();
  const row = page.getByRole("listitem").filter({ hasText: "Debugger" });
  await expect(row).toContainText("Can read logs");

  const ana = await signedIn(browser, members[0]);
  await ana.goto("/settings/tokens");
  await expect(ana.getByLabel("Token name")).toBeVisible();
  await expect(ana.getByRole("switch", { name: "Can read logs" })).toHaveCount(0);
});
