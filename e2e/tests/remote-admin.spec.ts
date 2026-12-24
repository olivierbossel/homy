import { expect, test } from "@playwright/test";
import { ADMIN_EMAIL, admin, api, household, signedIn } from "./helpers";

// Installation-wide settings: runs in the admin project (file name matches /admin\.spec/), one
// test at a time, and puts them back.
test.describe.configure({ mode: "serial" });

let adminToken: string;
const adminMember = () => ({ token: adminToken, id: "", email: ADMIN_EMAIL, name: "Ida Admin" });

test.beforeAll(async () => {
  adminToken = await admin();
});

test.afterAll(async () => {
  await api("PATCH", "/api/instance/remote", adminToken, {
    public_url: null,
    tunnel_enabled: false,
    relay_mode: "default",
  });
});

test("the admin sets a domain and gets the nginx and Caddy setups", async ({ browser }) => {
  const page = await signedIn(browser, adminMember());
  await page.goto("/admin");
  await page.getByRole("tab", { name: "Remote access" }).click();
  const remote = page.getByTestId("remote-access");
  await expect(remote.getByRole("heading", { name: "Remote access" })).toBeVisible();
  await expect(remote.getByTestId("summary-home")).toContainText("Ready");
  await expect(remote.getByTestId("summary-web")).toContainText("Not set up");

  const domain = page.getByTestId("domain-panel");
  await domain.getByLabel("Public address").fill("homy-e2e.invalid");
  await domain.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Saved")).toBeVisible();
  await expect(remote.getByTestId("summary-web")).toContainText("https://homy-e2e.invalid");

  // The nginx block is written for that domain, forwarding to Homy's port.
  const nginx = domain.getByTestId("nginx-config");
  await expect(nginx).toContainText("server_name homy-e2e.invalid;");
  await expect(nginx).toContainText("proxy_pass http://127.0.0.1:");
  await domain.getByLabel("Homy's address, as nginx sees it").fill("192.168.1.20:8787");
  await expect(nginx).toContainText("proxy_pass http://192.168.1.20:8787;");

  await domain.getByRole("tab", { name: "Caddy" }).click();
  await expect(domain.getByTestId("caddy-config")).toContainText("homy-e2e.invalid {");

  // The check says the domain doesn't resolve, and what to do.
  await domain.getByRole("button", { name: "Check" }).click();
  const steps = domain.getByTestId("check-steps");
  await expect(steps.locator("[data-status=failed]")).toContainText(
    "The domain points to an address",
  );
  await expect(steps).toContainText("Add an A (or AAAA) record");

  // Redirects registered with Google now use it.
  const info = await api("GET", "/api/remote/connect-info", adminToken);
  expect(info.json.public_url).toBe("https://homy-e2e.invalid");

  await domain.getByRole("button", { name: "Remove" }).click();
  await expect(remote.getByTestId("summary-web")).toContainText("Not set up");
});

test("the admin turns the tunnel on and gets a pairing code", async ({ browser }) => {
  const page = await signedIn(browser, adminMember());
  await page.goto("/admin");
  await page.getByRole("tab", { name: "Remote access" }).click();
  const tunnel = page.getByTestId("tunnel-panel");

  // Direct connections only: the test needs no relay on the internet.
  await tunnel.getByRole("combobox", { name: "Relay" }).click();
  await page.getByRole("option", { name: "No relay (direct connections only)" }).click();
  await expect(tunnel).toContainText("Nothing goes through a third party");

  await tunnel.getByRole("switch", { name: "Turn on the tunnel" }).click();
  await expect(tunnel.getByTestId("tunnel-status")).toContainText("Running");
  await expect(tunnel.getByRole("img", { name: "Pairing code as a QR code" })).toBeVisible();
  const code = (await tunnel.getByTestId("pairing-code").textContent()) ?? "";
  expect(code).toMatch(/^homy[a-z2-7]+$/);
  await expect(page.getByTestId("summary-apps")).toContainText("Ready");

  // Members' apps learn the same code once signed in.
  const { owner } = await household();
  const info = await api("GET", "/api/remote/connect-info", owner.token);
  expect(info.json.ticket).toBe(code);

  await tunnel.getByRole("switch", { name: "Turn on the tunnel" }).click();
  await expect(tunnel.getByTestId("pairing-code")).toHaveCount(0);
  expect((await api("GET", "/api/remote/connect-info", owner.token)).json.ticket).toBeNull();
});

test("a member can't see or change remote access", async ({ browser }) => {
  const { owner } = await household();
  expect((await api("GET", "/api/instance/remote", owner.token)).status).toBe(403);
  expect(
    (await api("PATCH", "/api/instance/remote", owner.token, { public_url: "https://x.example" }))
      .status,
  ).toBe(403);
  expect((await api("POST", "/api/instance/remote/check", owner.token)).status).toBe(403);
  const page = await signedIn(browser, owner);
  await page.goto("/admin");
  await expect(page).toHaveURL(/\/$/);
});
