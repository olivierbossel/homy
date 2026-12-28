import { sideways, smallControls, withoutPointer } from "./comfort";
import { API_URL, api, household, PASSWORD, signedIn } from "./helpers";
import { fakePhone } from "./phone";
import { type Browser, expect, type Page, test } from "./test";

declare global {
  interface Window {
    /** Opens a link as the system would. */
    openHomyLink?: (link: string) => void;
    /** The addresses the app asked for their health. */
    probed?: string[];
  }
}

interface Native {
  servers?: { id: string; name: string; version: string; urls: string[] }[];
  /** The system keeps the app off the home network. */
  networkOff?: boolean;
  /** What the camera reads; null: closed; "denied": no permission. */
  scans?: string | null;
  /** What addresses answer, instead of asking them. */
  answers?: Record<string, unknown>;
}

const OPTIONS = { language: "en" };

/** The native side of an installed app, played in the page. */
async function native(page: Page, options: Native) {
  await page.addInitScript((o: Native) => {
    window.probed = [];
    (window as unknown as Record<string, unknown>).__HOMY_FAKE_SETUP__ = {
      find: async () => (o.networkOff ? null : (o.servers ?? [])),
      scan:
        o.scans === undefined
          ? undefined
          : async () => {
              if (o.scans === "denied") throw new Error("camera");
              return o.scans;
            },
      probe: async (url: string) => {
        window.probed?.push(url);
        if (o.networkOff) return { kind: "network_off" };
        if (o.answers && url in o.answers) return o.answers[url];
        try {
          const r = await fetch(`${url}/api/health`);
          return { kind: "answer", status: r.status, body: await r.json().catch(() => null) };
        } catch {
          return { kind: "unreachable" };
        }
      },
      onLink: (open: (link: string) => void) => {
        window.openHomyLink = open;
        return () => {};
      },
    };
  }, options);
}

/** An app that was never set up. */
async function fresh(
  browser: Browser,
  options: Native & { language?: string; viewport?: { width: number; height: number } } = {},
) {
  // The server has accounts, whatever ran before.
  await household();
  const { language, viewport, ...rest } = { ...OPTIONS, ...options };
  const ctx = await browser.newContext(viewport ? { viewport } : {});
  await ctx.addInitScript((l) => {
    if (!localStorage.getItem("homy.language")) localStorage.setItem("homy.language", l);
  }, language);
  const page = await ctx.newPage();
  await native(page, rest);
  await page.goto("/connect");
  return page;
}

const have = (page: Page) => page.getByRole("button", { name: /^I have a Homy server/ });
const address = (page: Page) => page.getByLabel("Address or pairing code");
const next = (page: Page) => page.getByRole("button", { name: "Continue" });
const confirmTitle = (page: Page) => page.getByRole("heading", { name: "Is this your Homy?" });
const yes = (page: Page) => page.getByRole("button", { name: "Yes, connect" });

test("a new app finds the server of the home network and signs in @mobile", async ({ browser }) => {
  const { owner } = await household();
  const page = await fresh(browser, {
    servers: [{ id: "a", name: "Maison", version: "0.1.0", urls: [API_URL] }],
  });
  await have(page).click();
  await page.getByRole("button", { name: /^Maison/ }).click();
  await expect(confirmTitle(page)).toBeVisible();
  await expect(page.getByText("Maison", { exact: true })).toBeVisible();
  await expect(page.getByText(API_URL)).toBeVisible();
  await expect(page.getByText("Direct", { exact: true })).toBeVisible();
  await yes(page).click();
  await page.getByLabel("Email").fill(owner.email);
  await page.getByLabel("Password").fill(PASSWORD);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(
    page.getByRole("heading", { name: /Good (morning|afternoon|evening)/ }),
  ).toBeVisible();
});

test("everything works with the keyboard alone", async ({ browser }) => {
  const page = await fresh(browser);
  await have(page).focus();
  await page.keyboard.press("Enter");
  await address(page).focus();
  await page.keyboard.type(API_URL.replace("http://", ""));
  await page.keyboard.press("Enter");
  await expect(yes(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Welcome back")).toBeVisible();
});

test("the check says what is wrong, and how to fix it", async ({ browser }) => {
  const health = {
    status: "ok",
    version: "0.0.1",
    database: "ok",
    signup: "open",
    first_run: false,
  };
  const answer = (body: unknown, status = 200) => ({ kind: "answer", status, body });
  const page = await fresh(browser, {
    answers: {
      "http://off.local:1": { kind: "unreachable" },
      "https://off.local:1": { kind: "unreachable" },
      "http://printer.local:80": answer("<html>"),
      "https://nas.example.org": { kind: "certificate" },
      "https://old.example.org": answer(health),
    },
  });
  await have(page).click();
  const problem = page.getByRole("alert");
  const says = async (typed: string, text: RegExp) => {
    await address(page).fill(typed);
    await next(page).click();
    await expect(problem).toHaveText(text);
  };
  await says("off.local:1", /Nothing answers there/);
  await says("https://nas.example.org", /certificate isn't valid/);
  await says("old.example.org", /too old for this app/);
  await says("http://homy.example.org", /outside your home/);
  await says(`homy${"a2".repeat(30)}`, /pairing code|Pairing codes/i);
  await says("not an address", /isn't an address/);
  // Nothing was saved: the app still has no other server.
  const saved = await page.evaluate(() => localStorage.getItem("homy.session"));
  expect(saved ?? "").not.toContain("example.org");
});

test("Try again checks the same server again", async ({ browser }) => {
  const page = await fresh(browser, {
    servers: [{ id: "a", name: "Maison", version: "0.1.0", urls: [`${API_URL}/moved`] }],
  });
  let up = false;
  await page.route("**/moved/api/health", async (route) =>
    up
      ? route.fulfill({ response: await route.fetch({ url: `${API_URL}/api/health` }) })
      : route.abort(),
  );
  await have(page).click();
  await page.getByRole("button", { name: /^Maison/ }).click();
  await expect(page.getByRole("alert")).toHaveText(/Nothing answers there/);
  up = true;
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(confirmTitle(page)).toBeVisible();
  await page.getByRole("button", { name: "Choose another" }).click();
  await expect(address(page)).toBeVisible();
});

test("a QR code with an invitation leads to the account form @mobile", async ({ browser }) => {
  const { owner } = await household();
  const invite = await api("POST", "/api/households/current/invites", owner.token, {
    role: "member",
    profile: "adult",
  });
  const code: string = invite.json.code;
  const page = await fresh(browser, {
    scans: `homy://connect?server=${encodeURIComponent(API_URL)}&invite=${code}`,
  });
  await have(page).click();
  await page.getByRole("button", { name: "Scan a QR code" }).click();
  await yes(page).click();
  await expect(page.getByText("Create your account")).toBeVisible();
  await expect(page.getByLabel(/^Invite code/)).toHaveValue(code);
});

test("without the camera, the other ways stay", async ({ browser }) => {
  const page = await fresh(browser, { scans: "denied" });
  await have(page).click();
  await page.getByRole("button", { name: "Scan a QR code" }).click();
  await expect(page.getByRole("alert")).toHaveText(/may not use the camera/);
  await expect(address(page)).toBeEnabled();
});

test("kept off the home network, the app says how to allow it", async ({ browser }) => {
  const page = await fresh(browser, { networkOff: true });
  await have(page).click();
  const why = page.getByRole("alert").filter({ hasText: /may not use your home network/ });
  await expect(why).toHaveCount(1);
  await address(page).fill("192.168.1.20");
  await next(page).click();
  await expect(why).toHaveCount(2);
  await expect(page.getByRole("button", { name: "Try again" })).toBeVisible();
});

test("a link contacts nothing before the member says yes", async ({ browser }) => {
  const page = await fresh(browser);
  await expect(have(page)).toBeVisible();
  const link = `homy://connect?server=${encodeURIComponent(API_URL)}&token=stolen`;
  await page.evaluate((l) => window.openHomyLink?.(l), link);
  await expect(page.getByRole("heading", { name: "Connect to this server?" })).toBeVisible();
  await expect(page.getByText(API_URL)).toBeVisible();
  expect(await page.evaluate(() => window.probed)).toEqual([]);
  await next(page).click();
  await yes(page).click();
  await expect(page.getByText("Welcome back")).toBeVisible();
  expect(await page.evaluate(() => localStorage.getItem("homy.session"))).not.toContain("stolen");
});

test("a link that leads nowhere says so", async ({ browser }) => {
  const page = await fresh(browser);
  await expect(have(page)).toBeVisible();
  await page.evaluate(() => window.openHomyLink?.("homy://connect?server=javascript:alert(1)"));
  await expect(page.getByRole("alert")).toHaveText(/isn't complete/);
  await expect(address(page)).toBeVisible();
});

test("a member changes server from Settings", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  // The same server by another address, as another server would be.
  const other = API_URL.includes("localhost")
    ? API_URL.replace("localhost", "127.0.0.1")
    : API_URL.replace("127.0.0.1", "localhost");
  await native(page, { servers: [{ id: "b", name: "Chalet", version: "0.1.0", urls: [other] }] });
  await page.goto("/settings/preferences");
  await page.getByRole("link", { name: "Change server" }).click();
  await page.getByRole("button", { name: /^Chalet/ }).click();
  await expect(page.getByText("You will be signed out of the server you use now.")).toBeVisible();
  // Still signed in until the member confirms.
  await page.goBack();
  await expect(page.getByRole("link", { name: "Change server" })).toBeVisible();
  await page.getByRole("link", { name: "Change server" }).click();
  await page.getByRole("button", { name: /^Chalet/ }).click();
  await yes(page).click();
  await expect(page.getByText("Welcome back")).toBeVisible();
  const { status } = await api("GET", "/api/me", owner.token);
  expect(status).toBe(401);
});

test("someone without a server learns what it takes", async ({ browser }) => {
  const page = await fresh(browser);
  await page.getByRole("button", { name: /^I don't have one yet/ }).click();
  await expect(page.getByRole("heading", { name: "Homy needs a server" })).toBeVisible();
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await expect(have(page)).toBeVisible();
});

test("every step fits a small phone in French @mobile", async ({ browser }) => {
  const page = await fresh(browser, {
    language: "fr",
    viewport: { width: 360, height: 740 },
    scans: null,
    servers: [
      { id: "a", name: "La maison de la famille Brunner", version: "0.1.0", urls: [API_URL] },
    ],
  });
  const fits = async () => {
    expect(await smallControls(page)).toEqual([]);
    expect(await sideways(page)).toBe(0);
    expect(await withoutPointer(page)).toEqual([]);
  };
  await expect(page.getByRole("heading", { name: "Bienvenue dans Homy" })).toBeVisible();
  await fits();
  await page.getByRole("button", { name: /^Je n’en ai pas/ }).click();
  await expect(page.getByRole("heading", { name: "Homy a besoin d’un serveur" })).toBeVisible();
  await fits();
  await page.getByRole("button", { name: "Il est installé : continuer" }).click();
  const found = page.getByRole("button", { name: /^La maison/ });
  await expect(found).toBeVisible();
  await fits();
  await found.click();
  await expect(page.getByRole("heading", { name: "Est-ce votre Homy ?" })).toBeVisible();
  await fits();
});

test("a phone offers its photo backup once, after the first sign-in", async ({ browser }) => {
  const { owner } = await household();
  const page = await fresh(browser);
  await fakePhone(page, { folders: [], assets: [] });
  const signIn = async () => {
    await page.goto("/connect");
    await have(page).click();
    await address(page).fill(API_URL);
    await next(page).click();
    await yes(page).click();
    await page.getByLabel("Email").fill(owner.email);
    await page.getByLabel("Password").fill(PASSWORD);
    await page.getByRole("button", { name: "Sign in" }).click();
  };
  const today = page.getByRole("heading", { name: /Good (morning|afternoon|evening)/ });
  await signIn();
  await expect(page.getByRole("heading", { name: "Back up this phone's photos?" })).toBeVisible();
  await page.getByRole("button", { name: "Not now" }).click();
  await expect(today).toBeVisible();
  await page.evaluate(() => localStorage.removeItem("homy.session"));
  await signIn();
  await expect(today).toBeVisible();
});
