// Todo: a family project with sections, people, sub-tasks and comments, and everyone's own lists.
import type { Member, Seed } from "../context.ts";
import type { Row } from "../lib/api.ts";
import { day } from "../lib/dates.ts";

/** Who a step acts for: a member here, or a person of the demo family. */
type Who = Pick<Member, "api" | "id">;

interface Task {
  title: string;
  description?: string;
  who?: Who;
  due?: number;
  time?: string;
  priority?: "low" | "medium" | "high";
  repeat?: { every: number; unit: "day" | "week" | "month" | "year"; from?: "due" | "done" };
  /** A text file on it. */
  file?: [string, string];
  subtasks?: Task[];
  comments?: [Who, string][];
  /** Who completed it. */
  doneBy?: Who;
}

/** A list with its tasks by section; "" holds those without one. */
export async function todoList(
  m: Who,
  name: string,
  space: string,
  sections: Record<string, Task[]>,
) {
  const l = await m.api.post<Row>("/api/todo/lists", { name, space });
  const add = async (t: Task, more: { section_id?: string; parent_id?: string }) => {
    const [made] = await m.api.post<Row[]>(`/api/todo/lists/${l.id}/tasks`, {
      tasks: [
        {
          title: t.title,
          description: t.description,
          assignee_id: t.who?.id,
          due_date: t.due === undefined ? undefined : day(t.due),
          due_time: t.time,
          priority: t.priority,
          repeat: t.repeat,
          ...more,
        },
      ],
    });
    if (!made) throw new Error(`the task "${t.title}" was not added`);
    for (const s of t.subtasks ?? []) await add(s, { parent_id: made.id });
    for (const [who, body] of t.comments ?? [])
      await who.api.post(`/api/todo/tasks/${made.id}/comments`, { body });
    if (t.file)
      await m.api.upload(`/api/todo/tasks/${made.id}/files`, {
        name: t.file[0],
        type: "text/plain",
        bytes: t.file[1],
      });
    if (t.doneBy) await t.doneBy.api.put(`/api/todo/tasks/${made.id}/done`, { done: true });
  };
  for (const [section, tasks] of Object.entries(sections)) {
    const s = section
      ? await m.api.post<Row>(`/api/todo/lists/${l.id}/sections`, { name: section })
      : null;
    for (const t of tasks) await add(t, s ? { section_id: s.id } : {});
  }
  return l;
}

export default async function todo(seed: Seed) {
  const { gisele, olivier, sebastien, fanny } = seed.users;
  const kitchen = await todoList(gisele, "Rénovation cuisine", "family", {
    "": [
      {
        title: "Choisir la date des travaux",
        who: olivier,
        due: 2,
        priority: "high",
        comments: [
          [gisele, "Plutôt pendant les vacances scolaires ?"],
          [olivier, "Oui, je demande au menuisier."],
        ],
      },
    ],
    Devis: [
      {
        title: "Rappeler le menuisier",
        description: "Demander si la livraison des façades est comprise.",
        who: olivier,
        due: 0,
        time: "14:00",
        file: ["mesures-cuisine.txt", "Façade A : 60 × 72 cm\nFaçade B : 45 × 72 cm\n"],
      },
      { title: "Comparer les plans de travail", who: gisele, due: 5, priority: "medium" },
      { title: "Demander un devis électricité", who: gisele, due: -3, doneBy: gisele },
    ],
    Travaux: [
      {
        title: "Vider les placards",
        who: gisele,
        due: 12,
        subtasks: [
          { title: "Vaisselle", who: sebastien, doneBy: sebastien },
          { title: "Épicerie", who: gisele },
          { title: "Produits sous l’évier", who: olivier },
        ],
      },
      { title: "Réserver la benne", due: 14 },
    ],
  });
  // The joiner follows along, without an account.
  await gisele.api.post("/api/todo-shares", { list_id: kitchen.id, name: "Pour le menuisier" });
  await todoList(gisele, "Personnel", "mine", {
    "": [
      { title: "Arroser les plantes", due: 0, repeat: { every: 3, unit: "day", from: "done" } },
      { title: "Renouveler la carte d’identité", due: -1, priority: "high" },
      { title: "Prendre rendez-vous chez le dentiste", due: 1, priority: "medium" },
      { title: "Rendre les livres à la bibliothèque", due: 4 },
      { title: "Trier les habits d’hiver", priority: "low" },
    ],
  });
  const holidays = await todoList(gisele, "Départ en vacances", "family", {
    "": [{ title: "Vérifier les passeports", priority: "high" }],
    "La veille": [
      { title: "Vider le frigo" },
      {
        title: "Préparer les valises",
        subtasks: [{ title: "Trousse de toilette" }, { title: "Chargeurs" }],
      },
    ],
    "En partant": [{ title: "Baisser le chauffage" }, { title: "Sortir les poubelles" }],
  });
  await gisele.api.post(`/api/todo/lists/${holidays.id}/copy`, {
    name: "Départ en vacances",
    space: "family",
    template: true,
  });
  await gisele.api.del(`/api/todo/lists/${holidays.id}`);
  await todoList(olivier, "Voiture", "mine", {
    "": [
      { title: "Changer les pneus", due: 9 },
      { title: "Contrôler l’assurance", due: 25 },
    ],
  });
  await todoList(sebastien, "Examens", "mine", {
    Maths: [
      { title: "Réviser les intégrales", due: 3 },
      { title: "Faire la série 8", due: 1 },
    ],
    Allemand: [{ title: "Lire le chapitre 4", due: 6 }],
  });
  await todoList(fanny, "Mon exposé", "mine", {
    "": [
      { title: "Choisir un animal", due: 2 },
      { title: "Dessiner l’affiche", due: 8 },
    ],
  });
  seed.log("5 lists (1 Family, 4 private), a template and a link");
}
