import { addFiles, api, household, type Member, png, signedIn } from "./helpers";
import { expect, type Page, test } from "./test";

const image = (name: string, rgb: [number, number, number] = [220, 140, 60]) => ({
  name,
  mimeType: "image/png",
  buffer: Buffer.from(png(64, 48, rgb)),
});

const windowOf = (page: Page, name = "Add photos") => page.getByRole("dialog", { name });

/** Drop or paste files on the page, the way the browser hands them over. */
async function hand(page: Page, how: "drop" | "paste", files: ReturnType<typeof image>[]) {
  await page.evaluate(
    ([how, files]) => {
      const data = new DataTransfer();
      for (const f of files)
        data.items.add(
          new File([Uint8Array.from(atob(f.b64), (c) => c.charCodeAt(0))], f.name, {
            type: f.type,
          }),
        );
      const on = document.querySelector("main h1") ?? document.body;
      if (how === "paste")
        on.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true }));
      else
        for (const type of ["dragenter", "dragover", "drop"])
          on.dispatchEvent(
            new DragEvent(type, { dataTransfer: data, bubbles: true, cancelable: true }),
          );
    },
    [
      how,
      files.map((f) => ({ name: f.name, type: f.mimeType, b64: f.buffer.toString("base64") })),
    ] as const,
  );
}

const names = async (m: Member) =>
  (await api("GET", "/api/photos", m.token)).json.items
    .map((p: { filename: string }) => p.filename)
    .sort();

test("photos dropped or pasted wait in the window until their space is confirmed", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  await expect(page.getByText("No photos yet")).toBeVisible();

  await hand(page, "drop", [image("a.png"), image("b.png", [10, 90, 200])]);
  const dialog = windowOf(page);
  const files = dialog.getByRole("list", { name: "Files to add" });
  await expect(files.getByRole("listitem")).toHaveCount(2);
  await expect(dialog.getByText("Only you can see it.")).toBeVisible();
  await hand(page, "paste", [image("c.png", [60, 220, 140])]);
  await expect(files.getByRole("listitem")).toHaveCount(3);
  // Nothing was sent yet, and one is left out.
  expect(await names(owner)).toEqual([]);
  await dialog.getByRole("button", { name: "Leave out b.png" }).click();
  await dialog.getByRole("button", { name: "Family", exact: true }).click();
  await expect(dialog.getByText("Everyone in the household can see it.")).toBeVisible();
  await dialog.getByRole("button", { name: "Add 2 photos" }).click();
  await expect(page.getByText("2 photos added")).toBeVisible();
  await expect(page.getByText("Added to Family")).toBeVisible();
  expect(await names(ana)).toEqual(["a.png", "c.png"]);

  // The next time starts in Mine again.
  await hand(page, "paste", [image("d.png", [200, 20, 90])]);
  await expect(dialog.getByRole("button", { name: "Mine", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  // What isn't a photo is refused, and closing the window forgets the files.
  await hand(page, "drop", [
    { name: "note.txt", mimeType: "text/plain", buffer: Buffer.from("x") },
  ]);
  await expect(page.getByText(/^Photos takes JPEG/)).toBeVisible();
  await expect(files.getByRole("listitem")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await page.getByRole("button", { name: "Add photos" }).first().click();
  await expect(files).toHaveCount(0);
});

test("adding a photo with the keyboard alone", async ({ browser }) => {
  const { owner } = await household();
  const page = await signedIn(browser, owner);
  await page.goto("/photos");
  await page.getByRole("button", { name: "Add photos" }).first().focus();
  await page.keyboard.press("Enter");
  const dialog = windowOf(page);
  await expect(dialog.getByRole("button", { name: "Choose files" })).toBeFocused();
  const chooser = page.waitForEvent("filechooser");
  await page.keyboard.press("Enter");
  await (await chooser).setFiles(image("a.png"));
  await expect(dialog.getByRole("button", { name: "Add more" })).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(dialog.getByRole("button", { name: "Mine", exact: true })).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await expect(dialog.getByText("Everyone in the household can see it.")).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(dialog.getByRole("button", { name: "Add 1 photo" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Added to Family")).toBeVisible();
});

test("in a Family album or folder, the window starts in Family and says where", async ({
  browser,
}) => {
  const { owner } = await household();
  const family = { space: "family" };
  await api("POST", "/api/albums", owner.token, { name: "Zermatt", ...family });
  const folder = await api("POST", "/api/folders", owner.token, { name: "House", ...family });
  expect(folder.status, JSON.stringify(folder.json)).toBe(201);
  const page = await signedIn(browser, owner);
  const starts = async (dialog: ReturnType<typeof windowOf>, into: string) => {
    await expect(dialog.getByRole("button", { name: "Family", exact: true })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await expect(dialog.getByText(`They also go into “${into}”.`)).toBeVisible();
    await page.keyboard.press("Escape");
  };

  await page.goto("/photos");
  await page.getByRole("button", { name: /^Zermatt/ }).click();
  await page.getByRole("button", { name: "Add photos" }).first().click();
  await starts(windowOf(page), "Zermatt");
  await addFiles(page, image("peak.png"));
  await expect(page.getByText("Added to Family")).toBeVisible();
  await expect(page.getByText("1 photo", { exact: true })).toBeVisible();

  await page.goto("/documents");
  await page
    .getByRole("navigation", { name: "Folders" })
    .getByRole("button", { name: "House", exact: true })
    .click();
  await page.getByRole("button", { name: "Upload" }).first().click();
  await starts(windowOf(page, "Upload"), "House");
  const lease = { name: "Lease.txt", mimeType: "text/plain", buffer: Buffer.from("the lease") };
  await addFiles(page, lease);
  await expect(page.getByText("1 file added")).toBeVisible();
  const docs = (await api("GET", "/api/documents", owner.token)).json.items;
  expect(docs[0]).toMatchObject({ folder_id: folder.json.id, space_id: folder.json.space_id });
});

test("what a child adds to Family waits for a parent", async ({ browser }) => {
  const { owner, members } = await household([{ name: "Léo Keller", child: true }]);
  const [leo] = members;
  const page = await signedIn(browser, leo);
  await page.goto("/photos");
  await addFiles(page, image("drawing.png"), "Family");
  await expect(page.getByText("1 photo added")).toBeVisible();
  await expect(page.getByRole("button", { name: /^Added .*Waiting for/ })).toBeVisible();
  // It stays in Léo's space, which his mother's lists leave out until she selects it: her approvals
  // have it all the same.
  const waiting = (await api("GET", "/api/households/current/approvals", owner.token)).json;
  expect(waiting).toHaveLength(1);
  expect(waiting[0]).toMatchObject({ kind: "photo", title: "drawing.png", owner_id: leo.id });
});

test("@mobile photos fit a phone: no sideways scroll, the window too", async ({ browser }) => {
  const { owner } = await household();
  for (const name of ["Summer holidays", "Grandma's birthday", "Zermatt", "The new house"])
    await api("POST", "/api/albums", owner.token, { name });
  const page = await signedIn(browser, owner, { viewport: { width: 412, height: 900 } });
  await page.goto("/photos");
  await expect(page.getByRole("button", { name: /^Zermatt/ })).toBeAttached();
  const fits = () =>
    page.evaluate(
      () => document.documentElement.scrollWidth <= document.documentElement.clientWidth,
    );
  expect(await fits()).toBe(true);
  await addFiles(page, image("a-photo-with-a-very-long-name-straight-from-the-camera-roll.png"));
  await expect(page.getByText("1 photo added")).toBeVisible();
  await expect(page.getByRole("button", { name: "Select" })).toBeVisible();
  await page.getByRole("button", { name: "Options", exact: true }).click();
  await expect(page.getByRole("menuitem", { name: "Slideshow" })).toBeVisible();
  await page.keyboard.press("Escape");
  expect(await fits()).toBe(true);
});
