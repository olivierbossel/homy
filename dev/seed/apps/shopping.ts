// Shopping: the family's lists (Gisèle does the groceries), some items already in the basket.
import type { Member, Seed } from "../context.ts";
import type { Row } from "../lib/api.ts";

async function list(
  m: Member,
  name: string,
  space: string,
  items: string[],
  checked: string[] = [],
) {
  const l = await m.api.post<Row>("/api/shopping/lists", { name, space });
  for (const text of [...items, ...checked])
    await m.api.post(`/api/shopping/lists/${l.id}/items`, { text });
  if (checked.length) {
    const all = await m.api.get<{ id: string; name: string }[]>(
      `/api/shopping/lists/${l.id}/items`,
    );
    for (const it of all)
      if (checked.some((c) => c.toLowerCase().includes(it.name.toLowerCase())))
        await m.api.patch(`/api/shopping/items/${it.id}`, { checked: true });
  }
  return l;
}

export default async function shopping(seed: Seed) {
  const { gisele, olivier, sebastien, fanny } = seed.users;
  await list(
    gisele,
    "Courses",
    "family",
    [
      "2 l lait",
      "Pain complet",
      "Gruyère AOP",
      "6 oeufs",
      "Pommes",
      "Bananes",
      "Pâtes",
      "Sauce tomate",
      "Yogourts nature",
      "Papier toilette",
      "Lessive",
      "Croquettes pour Pixel",
    ],
    ["Beurre", "Café en grains", "Salade"],
  );
  await list(olivier, "Bricolage", "family", [
    "Ampoules E27 LED",
    "Chevilles 6 mm",
    "Silicone sanitaire blanc",
    "Piles AA",
  ]);
  await list(gisele, "Pharmacie", "family", ["Dafalgan", "Pansements", "Crème solaire enfant"]);
  await list(gisele, "Idées cadeaux", "mine", [
    "Livre de cuisine pour Olivier",
    "Écharpe pour Mamie",
    "Lego pour le fils de Claire",
  ]);
  await list(sebastien, "Coloc' samedi", "mine", ["Chips", "Pizzas surgelées", "Coca", "Bière"]);
  await list(fanny, "Ma liste", "mine", ["Feutres", "Cahier licorne"]);
  seed.log("6 lists (3 Family, 3 private)");
}
