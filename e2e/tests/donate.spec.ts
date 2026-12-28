import { api, household, PASSWORD, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

const open = async (page: Page, name: string) => {
  await page.goto("/");
  await page.getByRole("button", { name, exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("menuitem", { name: "Report a problem" })).toBeVisible();
};
const support = (page: Page) => page.getByRole("menuitem", { name: "Support Homy" });

test("an adult opens the donate page from their menu, with the keyboard", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  // The website stays out of the tests.
  await page.context().route("https://homy.space/**", (r) => r.fulfill({ body: "Donate" }));
  await open(page, owner.name);
  await expect(support(page)).toBeVisible();
  const opened = page.context().waitForEvent("page");
  await page.keyboard.type("Support");
  await expect(support(page)).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(await opened).toHaveURL("https://homy.space/donate/");
});

test("children and guests aren't asked for money", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Mia Keller", child: true }]);
  const invite = await api("POST", "/api/households/current/invites", owner.token, {
    role: "member",
    profile: "guest",
    access_until: null,
  });
  const guest = await api("POST", "/api/auth/register", undefined, {
    email: `donate-guest-${Date.now()}@e2e.test`,
    name: "Mamie Rose",
    password: PASSWORD,
    invite_code: invite.json.code,
  });
  expect(guest.status, JSON.stringify(guest.json)).toBe(201);
  const rose = { ...guest.json.user, token: guest.json.token };
  for (const member of [members[0], rose]) {
    const page = await signedIn(browser, member);
    await open(page, member.name);
    await expect(support(page)).toHaveCount(0);
  }
});
