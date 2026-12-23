import { expect, test } from "@playwright/test";
import { api, household, signedIn } from "./helpers";
import { addPhoto, analysed, BLUE, ORANGE, openPhotos, useFaces } from "./photo-helpers";

/** The member's person in People, as the owner sees it. */
async function photosOf(token: string, person: string) {
  const people = (await api("GET", "/api/photos/people", token)).json as {
    id: string;
    photos: number;
  }[];
  return people.find((p) => p.id === person)?.photos ?? 0;
}

test("a member who lets face recognition back in is found in their photos again", async ({
  browser,
}) => {
  const { owner, members } = await household([{ name: "Ana Keller" }]);
  const [ana] = members;
  await useFaces(owner);
  await addPhoto(owner, "ana-1.png", ORANGE);
  await addPhoto(owner, "ana-2.png", ORANGE);
  await addPhoto(owner, "tom-1.png", BLUE);
  await addPhoto(owner, "tom-2.png", BLUE);
  await analysed(owner);
  const ids = (await api("GET", "/api/photos/people", owner.token)).json.map(
    (p: { id: string }) => p.id,
  );
  // Which one is Ana: the person of ana-1.png.
  const photos = (await api("GET", "/api/photos", owner.token)).json.items as {
    id: string;
    filename: string;
  }[];
  const ana1 = photos.find((p) => p.filename === "ana-1.png")?.id;
  let person = "";
  for (const id of ids) {
    const r = await api("GET", `/api/photos/search?person_id=${id}`, owner.token);
    if (r.json.items.some((p: { id: string }) => p.id === ana1)) person = id;
  }
  expect(person).not.toBe("");

  // Ana keeps out; a photo of her added meanwhile isn't recognised.
  let r = await api("PUT", "/api/photos/me", ana.token, { person_id: person, keep_out: true });
  expect(r.status, JSON.stringify(r.json)).toBe(200);
  await addPhoto(owner, "ana-3.png", ORANGE);
  await analysed(owner);
  expect(await photosOf(owner.token, person)).toBe(0);

  // Back in: all three photos of her are found again, in the background.
  r = await api("PUT", "/api/photos/me", ana.token, { person_id: person, keep_out: false });
  expect(r.status, JSON.stringify(r.json)).toBe(200);
  await expect.poll(() => photosOf(owner.token, person), { timeout: 30_000 }).toBe(3);

  const page = await signedIn(browser, owner);
  await openPhotos(page);
  await page.getByRole("tab", { name: "People" }).click();
  await expect(page.getByRole("button", { name: /, 3 photos$/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /, 2 photos$/ })).toBeVisible();
});
