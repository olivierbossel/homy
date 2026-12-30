// Rewards: what Fanny can win and has won, and her pocket money.
import type { Seed } from "../context.ts";
import type { Row } from "../lib/api.ts";
import { day, next } from "../lib/dates.ts";

interface Win {
  id: string;
  title: string;
}

export default async function rewards(seed: Seed) {
  const { olivier, fanny } = seed.users;
  const o = olivier.api;
  const offer = (body: object) => o.post<Row>("/api/rewards", { user_id: fanny.id, ...body });
  const did = (r: Row, count = 1) => fanny.api.post(`/api/rewards/${r.id}/progress`, { count });
  const waiting = async (title: string) =>
    (await o.get<{ to_approve: Win[] }>("/api/rewards")).to_approve.find((w) => w.title === title);

  // Pocket money.
  await o.put(`/api/pocket/${fanny.id}/allowance`, {
    amount_minor: 1_000,
    every: "week",
    next_on: day(next(6)),
  });
  for (const [kind, amount_minor, note, on] of [
    ["gift", 2_000, "Anniversaire de Mamie", -20],
    ["spend", 650, "Stickers et bonbons", -8],
    ["spend", 1_200, "Livre: Le Journal de Gurty", -3],
  ] as const)
    await o.post(`/api/pocket/${fanny.id}/entries`, { kind, amount_minor, note, on_date: day(on) });

  // Won and waiting to be given, half way, and waiting for a parent.
  const garden = "Aider Mamie au jardin";
  await did(
    await offer({ kind: "challenge", title: garden, reward: { prize: "Une glace chez Luigi" } }),
  );
  const agreed = await waiting(garden);
  if (agreed) await o.post(`/api/rewards/wins/${agreed.id}`, { approve: true });
  const books = await offer({
    kind: "challenge",
    title: "Lire 5 livres",
    target: 5,
    ends_on: day(45),
    reward: { amount_minor: 1_500 },
  });
  await did(books, 3);
  await did(
    await offer({
      kind: "challenge",
      title: "Nager 50 mètres sans s'arrêter",
      reward: { prize: "Une soirée crêpes avec une copine" },
    }),
  );

  // A streak, and a goal of everyone.
  const { chores } = await o.get<{ chores: { id: string; title: string }[] }>("/api/chores");
  const table = chores.find((c) => c.title === "Mettre la table");
  if (table)
    await offer({
      kind: "streak",
      chore_id: table.id,
      target: 7,
      reward: { prize: "2 places de cinéma" },
    });
  await offer({
    kind: "family",
    user_id: null,
    title: "20 tâches faites ensemble",
    target: 20,
    ends_on: day(60),
    reward: { prize: "Une journée au parc aquatique" },
  });
  await offer({
    kind: "challenge",
    user_id: olivier.id,
    title: "Courir 10 km",
    reward: { prize: "Des nouvelles baskets" },
  });

  // Tasks with a reward: one to do, one done that waits for a parent.
  const list = await o.post<Row>("/api/todo/lists", { name: "Fanny", space: "family" });
  const [, desk] = await o.post<Row[]>(`/api/todo/lists/${list.id}/tasks`, {
    tasks: [
      {
        title: "Réviser le vocabulaire d'anglais",
        assignee_id: fanny.id,
        due_date: day(3),
        reward: { amount_minor: 300 },
      },
      { title: "Trier les vieux jouets", assignee_id: fanny.id, reward: { amount_minor: 500 } },
    ],
  });
  if (desk) await fanny.api.put(`/api/todo/tasks/${desk.id}/done`, { done: true });
  seed.log("pocket money, 6 rewards, 2 tasks with one; 1 to give, 2 waiting");
}
