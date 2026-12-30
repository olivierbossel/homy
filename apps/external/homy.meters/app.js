import { onChange, onSubmit, ready, records, todo } from "./homy.js";

const WORDS = {
  en: {
    meter: "Meter",
    value: "Reading",
    read_on: "Date",
    family: "Share with the family",
    add: "Add",
    remove: "Delete",
    none: "No reading yet. Add the first one above.",
    since: "{n} since the one before",
    list: "To-do list",
    remind: "Remind me in a month",
    task: "Read the meters",
    reminded: "Added to {list}, for {date}.",
  },
  fr: {
    meter: "Compteur",
    value: "Relevé",
    read_on: "Date",
    family: "Partager avec la famille",
    add: "Ajouter",
    remove: "Supprimer",
    none: "Aucun relevé. Ajoutez le premier ci-dessus.",
    since: "{n} depuis le précédent",
    list: "Liste de tâches",
    remind: "Me le rappeler dans un mois",
    task: "Relever les compteurs",
    reminded: "Ajouté à {list}, pour le {date}.",
  },
};

const home = await ready;
const t = WORDS[home.language] ?? WORDS.en;
const number = new Intl.NumberFormat(home.language, { maximumFractionDigits: 3 });
const day = new Intl.DateTimeFormat(home.language, { dateStyle: "medium", timeZone: "UTC" });
const form = document.querySelector("#add");
const problem = document.querySelector("#problem");
const place = document.querySelector("#readings");

for (const el of document.querySelectorAll("[data-t]")) el.textContent = t[el.dataset.t];
const now = new Date();
form.read_on.value = new Date(now - now.getTimezoneOffset() * 60_000).toISOString().slice(0, 10);

function make(tag, text, props = {}) {
  return Object.assign(document.createElement(tag), { textContent: text, ...props });
}

async function attempt(work) {
  problem.textContent = "";
  try {
    await work();
  } catch (e) {
    problem.textContent = e.message;
  }
}

async function show() {
  const { records: all } = await records.list("readings", { sort: "-read_on" });
  const meters = Map.groupBy(all, (r) => r.data.meter);
  document
    .querySelector("#meters")
    .replaceChildren(...[...meters.keys()].map((value) => make("option", "", { value })));
  if (all.length === 0) return place.replaceChildren(make("p", t.none));
  place.replaceChildren(
    ...[...meters].flatMap(([meter, readings]) => {
      const list = make("ul", "");
      readings.forEach((r, i) => {
        const before = readings[i + 1];
        const row = make("li", "");
        const date = day.format(new Date(r.data.read_on));
        const used =
          before && t.since.replace("{n}", number.format(r.data.value - before.data.value));
        const remove = make("button", t.remove, { type: "button", className: "remove" });
        remove.setAttribute("aria-label", `${t.remove}: ${meter}, ${date}`);
        remove.onclick = () =>
          attempt(async () => {
            await records.remove("readings", r.id);
            await show();
          });
        row.append(
          make("strong", number.format(r.data.value)),
          make("span", [date, used].filter(Boolean).join(" · ")),
          remove,
        );
        list.append(row);
      });
      return [make("h2", meter), list];
    }),
  );
}

onSubmit(form, form.querySelector("button"), () => {
  void attempt(async () => {
    const data = {
      meter: form.meter.value.trim(),
      value: form.value.valueAsNumber,
      read_on: form.read_on.value,
    };
    await records.add("readings", data, form.family.checked ? "family" : undefined);
    form.value.value = "";
    form.value.focus();
    await show();
  });
});
/** Only for a member who allows it, and who has a list to put the task on. */
async function reminders() {
  if (!["todo:read", "todo:write"].every((p) => home.permissions.includes(p))) return;
  const lists = await todo.lists();
  if (lists.length === 0) return;
  const remind = document.querySelector("#remind");
  remind.list.replaceChildren(...lists.map((l) => make("option", l.name, { value: l.id })));
  onSubmit(remind, remind.querySelector("button"), () => {
    void attempt(async () => {
      const due = new Date(`${form.read_on.value}T00:00:00Z`);
      const wanted = due.getUTCDate();
      due.setUTCMonth(due.getUTCMonth() + 1);
      // The 31st of a shorter month is its last day.
      if (due.getUTCDate() !== wanted) due.setUTCDate(0);
      const { due_date } = await todo.add({
        list_id: remind.list.value,
        title: t.task,
        due_date: due.toISOString().slice(0, 10),
      });
      document.querySelector("#reminded").textContent = t.reminded
        .replace("{list}", remind.list.selectedOptions[0].text)
        .replace("{date}", day.format(new Date(due_date)));
    });
  });
  remind.hidden = false;
}

onChange(() => void attempt(show));
document.body.hidden = false;
await attempt(show);
// Todo may be off for this member: the readings work without it.
await reminders().catch(() => {});
