import { SERVER_APP_URL } from "../playwright.config";
import { sideways, smallControls } from "./comfort";
import { type Browser, expect, type Page, test } from "./test";

// The window of Homy Server (apps/server). Its native side is played in the page: the options it
// is given, and the server's news, sent as the real one sends them. The real one is tested with
// `cargo test` in apps/server/src-tauri, and whole on each system by `apps.yml`.

interface Options {
  data_dir: string;
  port: number;
  listen: string;
  name: string;
  discovery: boolean;
  tunnel: boolean;
}

interface Played {
  options?: Options | null;
  status?: Record<string, unknown>;
  /** Taken by another program. */
  taken?: number[];
  /** Folders that aren't empty and writable. */
  folders?: Record<string, Record<string, unknown>>;
  /** What the system's dialogs answer. */
  picks?: { folder?: string; backup?: string; target?: string };
  restoreFails?: string;
}

declare global {
  interface Window {
    /** What the window asked its native side, in order. */
    asked?: [string, unknown?][];
    tell?: (news: Record<string, unknown>) => void;
    accountMade?: boolean;
  }
}

const HOME: Options = {
  data_dir: "/home/zoe/homy",
  port: 8787,
  listen: "network",
  name: "",
  discovery: true,
  tunnel: false,
};
const RUNNING = {
  phase: "running",
  port: 8787,
  addresses: ["http://localhost:8787", "http://192.168.1.20:8787"],
};

async function open(
  browser: Browser,
  played: Played = {},
  { language = "en", viewport = { width: 760, height: 820 } } = {},
): Promise<Page> {
  const context = await browser.newContext({
    viewport,
    permissions: ["clipboard-read", "clipboard-write"],
  });
  await context.addInitScript((l) => localStorage.setItem("homy.language", l), language);
  await context.addInitScript((o: Played) => {
    const asked: [string, unknown?][] = [];
    window.asked = asked;
    let hear: (news: Record<string, unknown>) => void = () => {};
    let options = o.options ?? null;
    let status: Record<string, unknown> = {
      phase: "stopped",
      version: null,
      name: null,
      port: null,
      addresses: [],
      first_run: false,
      tunnel: { running: false, ticket: null, connected: false, error: null },
      reason: null,
      message: null,
      ...o.status,
    };
    const tell = (news: Record<string, unknown>) => {
      if (news.kind === "status") {
        status = { ...status, ...news };
        hear(status);
      } else hear(news);
    };
    window.tell = tell;
    const runs = () =>
      tell({
        kind: "status",
        phase: "running",
        reason: null,
        port: options?.port,
        addresses: [`http://localhost:${options?.port}`, `http://192.168.1.20:${options?.port}`],
      });
    const did = (what: string, then?: () => void) => async (arg?: unknown) => {
      asked.push(arg === undefined ? [what] : [what, arg]);
      then?.();
    };
    (window as unknown as Record<string, unknown>).__HOMY_FAKE_SERVER_APP__ = {
      setup: async () => ({
        options,
        error: null,
        default_data_dir: "/home/zoe/.local/share/homy",
        config: "/home/zoe/.config/homy/homy.toml",
      }),
      status: async () => status,
      logs: async () => ["INFO starting", "INFO ready on port 8787"],
      inspectFolder: async (path: string) => ({
        homy: false,
        occupied: false,
        writable: true,
        free_bytes: 200 * 1024 ** 3,
        ...o.folders?.[path],
      }),
      checkPort: async (port: number) =>
        o.taken?.includes(port) ? { free: false, next: port + 1 } : { free: true, next: null },
      save: async (next: Options) => {
        asked.push(["save", next]);
        options = next;
        runs();
      },
      start: did("start", runs),
      stop: did("stop", () => tell({ kind: "status", phase: "stopped", addresses: [] })),
      restart: did("restart", runs),
      setTunnel: did("setTunnel"),
      backup: did("backup"),
      restore: async (file: string) => {
        asked.push(["restore", file]);
        if (o.restoreFails) throw o.restoreFails;
      },
      trayWords: did("trayWords"),
      onNews: (h: typeof hear) => {
        hear = h;
        return () => {
          hear = () => {};
        };
      },
      pickFolder: async () => o.picks?.folder ?? null,
      pickBackup: async () => o.picks?.backup ?? null,
      pickBackupTarget: async () => o.picks?.target ?? null,
      opensAtLogin: async () => false,
      setOpensAtLogin: did("setOpensAtLogin"),
      open: did("open"),
      firstRun: async () => !window.accountMade,
    };
  }, played);
  const page = await context.newPage();
  await page.goto(SERVER_APP_URL);
  return page;
}

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });
const heading = (page: Page, name: string) => page.getByRole("heading", { name, exact: true });
const asked = (page: Page, what: string) =>
  page.evaluate((w) => (window.asked ?? []).filter(([a]) => a === w).map(([, arg]) => arg), what);
const tell = (page: Page, news: Record<string, unknown>) =>
  page.evaluate((n) => window.tell?.(n), news);
async function more(page: Page, item: string) {
  await button(page, "More").click();
  await page.getByRole("menuitem", { name: item }).click();
}

test("the first steps have an answer for everything, then open the browser", async ({
  browser,
}) => {
  const page = await open(browser, { status: { first_run: true } });
  await expect(heading(page, "Welcome to Homy Server")).toBeVisible();
  await button(page, "Begin").click();
  await expect(page.getByTestId("folder")).toHaveText("/home/zoe/.local/share/homy");
  await expect(page.getByText("200 GB free on this disk.")).toBeVisible();
  await button(page, "Continue").click();
  await expect(page.getByLabel("Port")).toHaveValue("8787");
  await button(page, "Continue").click();
  await button(page, "Start Homy").click();
  await expect(heading(page, "Homy is running")).toBeVisible();
  expect(await asked(page, "save")).toEqual([{ ...HOME, data_dir: "/home/zoe/.local/share/homy" }]);
  expect(await asked(page, "setOpensAtLogin")).toEqual([true]);

  await button(page, "Create your household").click();
  expect(await asked(page, "open")).toEqual(["http://localhost:8787"]);
  // Once the account exists, the window stops asking for it.
  await page.evaluate(() => {
    window.accountMade = true;
  });
  await expect(button(page, "Open Homy")).toBeVisible();
});

test("the first steps work with the keyboard alone, in French", async ({ browser }) => {
  const page = await open(browser);
  await expect(heading(page, "Welcome to Homy Server")).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(page.getByRole("radio", { name: "English" })).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("radio", { name: "Français" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(heading(page, "Bienvenue dans Homy Server")).toBeVisible();
  for (const [name, next] of [
    ["Commencer", "Où Homy doit-il garder vos données ?"],
    ["Continuer", "Qui peut l’utiliser ?"],
    ["Continuer", "Encore deux choix"],
    ["Démarrer Homy", "Homy fonctionne"],
  ] as const) {
    await tabTo(page, name);
    await page.keyboard.press("Enter");
    await expect(page.getByRole("heading", { name: apostrophes(next) })).toBeVisible();
  }
});

/** Straight or curly, as the words may have either. */
const apostrophes = (text: string) =>
  new RegExp(`^${text.replace(/[?.]/g, "\\$&").replace(/['’]/g, "['’]")}$`);

async function tabTo(page: Page, name: string) {
  const target = button(page, name);
  await expect(target).toBeEnabled();
  for (let i = 0; i < 12; i++) {
    if (await target.evaluate((el) => el === document.activeElement)) return;
    await page.keyboard.press("Tab");
  }
  throw new Error(`Tab never reached ${name}`);
}

test("a taken port gives the next free one", async ({ browser }) => {
  const page = await open(browser, { taken: [8787, 9000] });
  await button(page, "Begin").click();
  await button(page, "Continue").click();
  // The usual one is taken: the step opens with another.
  const port = page.getByLabel("Port");
  await expect(port).toHaveValue("8788");
  await port.fill("9000");
  await expect(page.getByText("Another program uses port 9000.")).toBeVisible();
  await expect(button(page, "Continue")).toBeDisabled();
  await button(page, "Use 9001").click();
  await expect(port).toHaveValue("9001");
  await port.fill("70000");
  await expect(page.getByText("A port is a number between 1 and 65535.")).toBeVisible();
  await expect(button(page, "Continue")).toBeDisabled();
});

test("a folder is checked before it is used", async ({ browser }) => {
  const folders = {
    "/mnt/photos": { occupied: true },
    "/mnt/old": { homy: true },
    "/mnt/locked": { writable: false },
  };
  for (const [folder, says, goes] of [
    ["/mnt/photos", "This folder holds other things.", false],
    ["/mnt/locked", "Homy can't write in this folder.", false],
    ["/mnt/old", "There is already a Homy here.", true],
  ] as const) {
    const page = await open(browser, { folders, picks: { folder } });
    await button(page, "Begin").click();
    await button(page, "Choose another folder").click();
    await expect(page.getByTestId("folder")).toHaveText(folder);
    await expect(page.getByText(says)).toBeVisible();
    await expect(button(page, "Continue")).toBeEnabled({ enabled: goes });
    await page.context().close();
  }
});

test("the window gives a code for the apps, and the addresses", async ({ browser }) => {
  const page = await open(browser, { options: HOME, status: RUNNING });
  const qr = page.getByRole("img", { name: "QR code to connect the Homy app" });
  await expect(qr).toHaveAttribute(
    "data-link",
    "homy://connect?server=http%3A%2F%2F192.168.1.20%3A8787",
  );
  await button(page, "Copy http://192.168.1.20:8787").click();
  await expect(page.getByText("Copied")).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(
    "http://192.168.1.20:8787",
  );
  // The tunnel comes up later: its code joins the QR code.
  const ticket = `endpoint${"a".repeat(80)}`;
  await tell(page, { kind: "status", tunnel: { running: true, ticket, connected: true } });
  await expect(qr).toHaveAttribute("data-link", new RegExp(`code=${ticket}`));
  await expect(page.getByText(ticket)).toBeVisible();

  // Only this computer: nothing for the others to scan.
  await tell(page, {
    kind: "status",
    addresses: ["http://127.0.0.1:8787"],
    tunnel: { running: false, ticket: null },
  });
  await expect(page.getByText("Only this computer can connect.")).toBeVisible();
  await expect(qr).toHaveCount(0);
});

test("stop, start and restart", async ({ browser }) => {
  const page = await open(browser, { options: HOME, status: RUNNING });
  await button(page, "Restart").click();
  await button(page, "Stop").click();
  await expect(heading(page, "Homy is stopped")).toBeVisible();
  await expect(button(page, "Open Homy")).toHaveCount(0);
  await button(page, "Start").click();
  await expect(heading(page, "Homy is running")).toBeVisible();
  expect((await asked(page, "restart")).length).toBe(1);
});

test("options are saved together, and nothing is moved", async ({ browser }) => {
  const page = await open(browser, {
    options: HOME,
    status: RUNNING,
    picks: { folder: "/mnt/big/homy" },
  });
  await more(page, "Options");
  const dialog = page.getByRole("dialog", { name: "Options" });
  await dialog.getByLabel("Port").fill("9100");
  await dialog.getByLabel("Its name").fill("Maison");
  await dialog.getByRole("switch", { name: "Reach it from anywhere" }).click();
  await dialog.getByRole("combobox", { name: "Who can connect" }).click();
  await page.getByRole("option", { name: "Only this computer" }).click();
  await dialog.getByRole("button", { name: "Choose another folder" }).click();
  await expect(dialog.getByText("Nothing is moved")).toBeVisible();
  await dialog.getByRole("button", { name: "Save and restart" }).click();
  await expect(dialog).toHaveCount(0);
  expect(await asked(page, "save")).toEqual([
    {
      data_dir: "/mnt/big/homy",
      port: 9100,
      listen: "computer",
      name: "Maison",
      discovery: true,
      tunnel: true,
    },
  ]);
  await expect(page.getByText("http://localhost:9100")).toBeVisible();
});

test("a server that can't start says why, and what to do", async ({ browser }) => {
  const page = await open(browser, {
    options: HOME,
    status: { phase: "failed", reason: "space", message: "os error 28" },
  });
  await expect(heading(page, "Homy could not start")).toBeVisible();
  await expect(page.getByText("The disk is full.")).toBeVisible();
  await tell(page, { kind: "status", reason: "port" });
  await expect(page.getByText("Another program uses its port.")).toBeVisible();
  // A reason that this window doesn't know yet still says something.
  await tell(page, { kind: "status", reason: "moon" });
  await expect(page.getByText("It stopped by itself.")).toBeVisible();
  await more(page, "Logs");
  await expect(page.getByText("INFO ready on port 8787")).toBeVisible();
  await page.getByRole("dialog").getByRole("button", { name: "Close" }).last().click();
  await button(page, "Try again").click();
  await expect(heading(page, "Homy is running")).toBeVisible();
});

test("back up to a file, and restore one after a confirmation", async ({ browser }) => {
  const page = await open(browser, {
    options: HOME,
    status: RUNNING,
    picks: { target: "/mnt/nas/homy.tar.gz", backup: "/mnt/nas/old.tar.gz" },
    restoreFails: "not a Homy backup",
  });
  await more(page, "Back up to a file");
  await expect(page.getByText("Backing up…")).toBeVisible();
  await tell(page, { kind: "backup", file: "/mnt/nas/homy.tar.gz", error: null });
  await expect(page.getByText("The backup is ready: /mnt/nas/homy.tar.gz")).toBeVisible();

  await more(page, "Restore a backup");
  const dialog = page.getByRole("dialog", { name: "Replace everything with this backup?" });
  await expect(dialog.getByText("old.tar.gz")).toBeVisible();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect(await asked(page, "restore")).toEqual([]);
  await more(page, "Restore a backup");
  await dialog.getByRole("button", { name: "Replace everything" }).click();
  await expect(page.getByText("could not be restored: not a Homy backup")).toBeVisible();
  expect(await asked(page, "restore")).toEqual(["/mnt/nas/old.tar.gz"]);
});

test("everything fits its smallest window, with comfortable controls", async ({ browser }) => {
  const small = { language: "fr", viewport: { width: 380, height: 560 } };
  const page = await open(browser, { options: HOME, status: RUNNING }, small);
  await expect(page.getByRole("heading", { name: "Homy fonctionne" })).toBeVisible();
  expect(await sideways(page)).toBe(0);
  expect(await smallControls(page)).toEqual([]);
  await button(page, "Plus").click();
  await page.getByRole("menuitem", { name: "Options" }).click();
  await expect(page.getByRole("dialog")).toBeVisible();
  expect(await smallControls(page)).toEqual([]);
});
