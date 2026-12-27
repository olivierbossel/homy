import { aiUse, api, household, signedIn } from "./helpers";
import {
  addPhoto,
  analysed,
  BLUE,
  ORANGE,
  openPhotos,
  testFacesReady,
  useFaces,
} from "./photo-helpers";
import { expect, test } from "./test";

const GREEN: [number, number, number] = [90, 200, 90];

test("another face model keeps people's names, and members who keep out stay out", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await useFaces(owner);
  await testFacesReady("test-faces-2");
  // One colour at a time, to know who is who.
  const personOf = async (name: string, rgb: [number, number, number]) => {
    const before = (await api("GET", "/api/photos/people", owner.token)).json;
    await addPhoto(owner, `${name}-1.png`, rgb);
    await addPhoto(owner, `${name}-2.png`, rgb);
    await analysed(owner);
    const people = (await api("GET", "/api/photos/people", owner.token)).json;
    const known = new Set(before.map((p: { id: string }) => p.id));
    return people.find((p: { id: string }) => !known.has(p.id)).id as string;
  };
  const hers = await personOf("ana", ORANGE);
  const lea = await personOf("lea", BLUE);
  const tom = await personOf("tom", GREEN);
  for (const [id, name] of [
    [lea, "Léa"],
    [tom, "Tom"],
  ])
    await api("PATCH", `/api/photos/people/${id}`, owner.token, { name });
  let r = await api("PUT", "/api/photos/me", ana.token, { person_id: hers, keep_out: true });
  expect(r.status, JSON.stringify(r.json)).toBe(200);

  // Ana can't change the model; the owner does, with the keyboard.
  r = await api("PUT", "/api/ai/capabilities/faces", ana.token, {
    source: "local",
    model_id: "test-faces-2",
  });
  expect(r.status).toBe(403);
  const page = await signedIn(browser, owner);
  await page.goto("/household/ai");
  const faces = aiUse(page, "Faces");
  await faces.model.focus();
  await page.keyboard.press("Enter");
  const picker = page.getByRole("dialog", { name: "Model · Faces" });
  await picker.getByRole("radio", { name: "Second faces model" }).focus();
  await page.keyboard.press("Space");
  await picker.getByRole("button", { name: "Use it", exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(faces.row).toContainText("Second faces model");
  await addPhoto(owner, "ana-3.png", ORANGE);
  await addPhoto(owner, "lea-3.png", BLUE);
  await analysed(owner);

  // Faces added meanwhile are grouped once the whole library is read.
  await expect
    .poll(
      async () => {
        const people = (await api("GET", "/api/photos/people", owner.token)).json;
        return people.map((p: { name: string; photos: number }) => `${p.name} ${p.photos}`).sort();
      },
      { timeout: 20_000 },
    )
    .toEqual(["Léa 3", "Tom 2"]);
  await openPhotos(page);
  await page.getByRole("tab", { name: "People" }).click();
  await expect(page.getByRole("button", { name: "Léa, 3 photos" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Tom, 2 photos" })).toBeVisible();
  // Nobody else: Ana isn't back as someone to name.
  await expect(page.getByRole("button", { name: "Add a name" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: /^Someone/ })).toHaveCount(0);
});
