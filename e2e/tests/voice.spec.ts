import { readFile } from "node:fs/promises";
import {
  aiUse,
  api,
  fakeOllama,
  household,
  linkTelegram,
  sendTelegram,
  signedIn,
  telegramFile,
  telegramSent,
  useOllama,
} from "./helpers";
import { expect, type Page, test } from "./test";

/** What the stand-in speech model hears, whatever is said. */
const SAID = "Add milk to the shopping list";

// Chromium's own microphone: it beeps every second.
test.use({
  permissions: ["microphone"],
  launchOptions: {
    args: ["--use-fake-device-for-media-stream", "--use-fake-ui-for-media-stream"],
  },
});

async function assistant(page: Page) {
  await page.goto("/");
  // The shortcut works once the app is there, a moment after the page.
  await expect(page.locator("main").getByRole("heading").first()).toBeVisible();
  await page.keyboard.press("ControlOrMeta+k");
  await page.getByRole("option", { name: "Ask Homy", exact: true }).click();
  const sheet = page.getByRole("dialog", { name: "Ask Homy" });
  await expect(sheet).toBeVisible();
  return {
    sheet,
    box: sheet.getByRole("textbox"),
    speak: sheet.getByRole("button", { name: "Speak", exact: true }),
    stop: sheet.getByRole("button", { name: "Stop and write it down" }),
    timer: sheet.getByRole("timer"),
  };
}

test("speak to the assistant with the keyboard, check the words, and send them", async ({
  browser,
}) => {
  const ollama = await fakeOllama("Milk is on the list.");
  try {
    const { owner } = await household();
    await useOllama(owner.token, ollama.url);
    const page = await signedIn(browser, owner);
    const a = await assistant(page);

    await a.speak.focus();
    await page.keyboard.press("Enter");
    await expect(a.timer).toHaveText("Listening · 0:02");
    // The same button stops, still focused.
    await expect(a.stop).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(a.box).toHaveValue(SAID);
    await expect(a.box).toBeFocused();
    // Nothing was asked yet: the member corrects it first.
    await expect(a.sheet.getByText("Milk is on the list.")).toHaveCount(0);
    await page.keyboard.type(" please");
    await page.keyboard.press("Enter");
    await expect(a.sheet.getByText(`${SAID} please`)).toBeVisible();
    await expect(a.sheet.getByText("Milk is on the list.")).toBeVisible();
  } finally {
    ollama.close();
  }
});

test("a dropped recording leaves what was typed", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  const a = await assistant(page);
  await a.box.fill("Bread");
  await a.speak.click();
  await expect(a.timer).toHaveText("Listening · 0:01");
  await a.sheet.getByRole("button", { name: "Drop the recording" }).click();
  await expect(a.timer).toHaveCount(0);
  await expect(a.box).toHaveValue("Bread");
  await expect(a.box).toBeFocused();

  // Speaking adds to it.
  await a.speak.click();
  await expect(a.timer).toHaveText("Listening · 0:01");
  await a.stop.click();
  await expect(a.box).toHaveValue(`Bread ${SAID}`);

  // The browser says no to the microphone.
  await page.evaluate(() => {
    navigator.mediaDevices.getUserMedia = () =>
      Promise.reject(new DOMException("denied", "NotAllowedError"));
  });
  await a.speak.click();
  await expect(page.getByText(/Homy can't use the microphone/)).toBeVisible();
});

test("a last tick of the clock doesn't leave the assistant listening", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  // The clock may tick once more between the end of a recording and the moment it is switched off,
  // which a busy device makes likely: here it always does.
  await page.addInitScript(() => {
    const [start, clear] = [window.setInterval, window.clearInterval];
    const ticks = new Map<unknown, () => void>();
    window.setInterval = ((tick: () => void, ms: number) => {
      const id = start(tick, ms);
      if (ms === 250) ticks.set(id, tick);
      return id;
    }) as typeof window.setInterval;
    window.clearInterval = (id) => {
      clear(id);
      ticks.get(id)?.();
      ticks.delete(id);
    };
  });
  const a = await assistant(page);
  await a.speak.click();
  // Long enough for the microphone to beep: a silence gives no words.
  await expect(a.timer).toHaveText(/Listening · 0:0[1-9]/);
  await a.stop.click();
  await expect(a.box).toHaveValue(SAID);
  await expect(a.timer).toHaveCount(0);
  // Dropping a recording ends the same way.
  await a.speak.click();
  await expect(a.timer).toBeVisible();
  await a.sheet.getByRole("button", { name: "Drop the recording" }).click();
  await expect(a.timer).toHaveCount(0);
  await expect(a.speak).toBeVisible();
});

test("the household chooses who listens, or to write", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const page = await signedIn(browser, owner);
  const member = await signedIn(browser, members[0]);
  await expect((await assistant(member)).speak).toBeVisible();

  await page.goto("/household/ai");
  const voice = aiUse(page, "Voice");
  await expect(voice.place("On this server")).toBeChecked();
  await expect(voice.row).toContainText("Tiny voice · on this server · recommended");
  await expect(voice.row).toContainText("Recommended online: OpenAI");

  // Online starts with a service that listens, and only that can be chosen.
  await voice.place("Online").click();
  const dialog = page.getByRole("dialog", { name: "Add a provider" });
  await expect(dialog.getByRole("combobox", { name: "Service" })).toContainText("OpenAI");
  await dialog.getByLabel("API key").fill("sk-test");
  await dialog.getByRole("button", { name: "Save" }).click();
  const uses = page.getByRole("dialog", { name: "Use OpenAI for…" });
  await expect(uses.getByRole("checkbox", { name: "Voice", exact: true })).toBeChecked();
  await expect(uses.getByText(/Recordings of what you say are sent to OpenAI/)).toBeVisible();
  await uses.getByRole("button", { name: "Not now" }).click();
  await expect(voice.place("On this server")).toBeChecked();

  await voice.place("Without AI").click();
  await expect(voice.row).toContainText("You write to the assistant.");
  await expect(voice.place("Without AI")).toBeChecked();
  const a = await assistant(member);
  await expect(a.box).toBeVisible();
  await expect(a.speak).toHaveCount(0);
  const refused = await api("PUT", "/api/ai/capabilities/voice", members[0].token, {
    source: "simple",
  });
  expect(refused.status).toBe(403);
});

test("a voice message in Telegram is heard and answered", async () => {
  const ollama = await fakeOllama("Milk is on the list.");
  try {
    const { owner } = await household();
    await useOllama(owner.token, ollama.url);
    const chat = await linkTelegram(owner, owner);
    const file = `voice-${chat}`;
    await telegramFile(
      file,
      await readFile(new URL("../../server/crates/homy-models/tests/voice.ogg", import.meta.url)),
    );
    await sendTelegram(chat, [
      { voice: { file_id: file, duration: 2, mime_type: "audio/ogg", file_size: 9000 } },
    ]);
    await expect
      .poll(async () => (await telegramSent(chat)).at(-1)?.text, { timeout: 15_000 })
      .toBe(`“${SAID}”\n\nMilk is on the list.`);
    // It is a question, not a file to sort out.
    expect((await api("GET", "/api/inbox", owner.token)).json.items).toEqual([]);
  } finally {
    ollama.close();
  }
});
