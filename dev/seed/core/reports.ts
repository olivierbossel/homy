// What members say went wrong, for Installation → Logs and Household → Logs: one still open, one
// handled.
import type { Seed } from "../context.ts";

export default async function reports(seed: Seed) {
  const { olivier, gisele, fanny } = seed.users;
  const about = { version: "0.1.0", platform: "web" };
  // A change just before it, so that the report has something to look up.
  const list = await gisele.api.post<{ id: string }>("/api/shopping/lists", {
    name: "Pour le chalet",
    space: "mine",
  });
  seed.ids.set("list:gisele-chalet", list.id);
  await gisele.api.post("/api/logs/reports", {
    ...about,
    text: "J'ai ajouté une liste et elle n'est pas apparue tout de suite.",
    screen: "/shopping",
  });
  const old = await fanny.api.post<{ id: string }>("/api/logs/reports", {
    ...about,
    text: "The photos took a long time to show this morning.",
    screen: "/photos",
  });
  await olivier.api.patch(`/api/instance/reports/${old.id}`, { handled: true });
  seed.log("2 problem reports, 1 handled");
}
