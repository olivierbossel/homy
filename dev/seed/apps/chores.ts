// Chores: the kids' tasks with rewards paid into Fanny's pocket money.
import type { Seed } from "../context.ts";
import type { Row } from "../lib/api.ts";

export default async function chores(seed: Seed) {
  const { olivier, gisele, sebastien, fanny } = seed.users;
  const o = olivier.api;
  const make = (title: string, repeats: string, assignee_id: string | null, reward_minor = 0) =>
    o.post<Row>("/api/chores", { title, repeats, assignee_id, reward_minor });

  const table = await make("Mettre la table", "daily", fanny.id, 50);
  const plants = await make("Arroser les plantes", "weekly", fanny.id, 200);
  await make("Promener Pixel", "daily", null);
  await make("Sortir les poubelles", "weekly", sebastien.id);
  await make("Passer l'aspirateur", "weekly", sebastien.id, 0);
  await make("Ranger la chambre", "weekly", fanny.id, 300);
  await make("Changer les draps", "weekly", gisele.id);
  await make("Nettoyer la voiture", "once", olivier.id);

  // Fanny ticked two: a parent approves one (the reward goes to her pocket money).
  for (const c of [table, plants]) await fanny.api.post(`/api/chores/${c.id}/done`);
  const board = await o.get<{ pending: { completion_id: string }[] }>("/api/chores");
  const first = board.pending?.[0];
  if (first) await o.post(`/api/chores/completions/${first.completion_id}`, { approve: true });
  seed.log("8 chores, Fanny's done ones: one approved, one waiting");
}
