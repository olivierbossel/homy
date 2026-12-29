import { describe, expect, it } from "vitest";
import { parseQuickAdd, parseTaskLine } from "./quick-add";

/** Wednesday 30 December 2026, 10:00, wherever the tests run. */
const NOW = new Date(2026, 11, 30, 10, 0);
const p = (n: number) => String(n).padStart(2, "0");
const show = (d: Date) =>
  `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
/** "Title | start | end", with days only for all-day events. */
const event = (line: string, now = NOW) => {
  const r = parseQuickAdd(line, now);
  if (r?.kind !== "event") return r;
  const cut = (d: Date) => (r.allDay ? show(d).slice(0, 10) : show(d));
  return `${r.title} | ${cut(r.start)} | ${cut(r.end)}`;
};
const list = (line: string) => {
  const r = parseQuickAdd(line, NOW);
  return r?.kind === "shopping" ? r.text : r;
};

describe("shopping", () => {
  it("adds what follows the verb", () => {
    expect(list("add milk")).toBe("milk");
    expect(list("Add 2 kg potatoes, eggs")).toBe("2 kg potatoes, eggs");
    expect(list("buy some bread")).toBe("bread");
    expect(list("add milk to the shopping list")).toBe("milk");
    expect(list("ajoute du lait")).toBe("lait");
    expect(list("Ajouter de l’huile à la liste de courses")).toBe("huile");
    expect(list("achète des œufs")).toBe("œufs");
  });
  it("needs a verb and a thing", () => {
    expect(list("milk")).toBeNull();
    expect(list("add")).toBeNull();
    expect(list("address")).toBeNull();
  });
});

describe("events", () => {
  it("reads a day and a time", () => {
    expect(event("dentist Tuesday 14:00")).toBe("Dentist | 2027-01-05 14:00 | 2027-01-05 15:00");
    expect(event("Dentiste mardi à 14h30")).toBe("Dentiste | 2027-01-05 14:30 | 2027-01-05 15:30");
    expect(event("lunch with Léa tomorrow at noon")).toBe(
      "Lunch with Léa | 2026-12-31 12:00 | 2026-12-31 13:00",
    );
    expect(event("tomorrow 9am call the bank")).toBe(
      "Call the bank | 2026-12-31 09:00 | 2026-12-31 10:00",
    );
    expect(event("yoga friday at 7")).toBe("Yoga | 2027-01-01 07:00 | 2027-01-01 08:00");
    expect(event("add dentist tomorrow 2:30 pm")).toBe(
      "Dentist | 2026-12-31 14:30 | 2026-12-31 15:30",
    );
  });
  it("reads how long it lasts", () => {
    expect(event("party saturday 20:00-23:30")).toBe("Party | 2027-01-02 20:00 | 2027-01-02 23:30");
    expect(event("cours jeudi de 14h à 16h")).toBe("Cours | 2026-12-31 14:00 | 2026-12-31 16:00");
    expect(event("party saturday 22:00 to 2:00")).toBe(
      "Party | 2027-01-02 22:00 | 2027-01-03 02:00",
    );
    expect(event("run tomorrow 7:00 for 45 min")).toBe("Run | 2026-12-31 07:00 | 2026-12-31 07:45");
    expect(event("film demain 20h pendant 1h30")).toBe(
      "Film | 2026-12-31 20:00 | 2026-12-31 21:30",
    );
  });
  it("lasts the whole day without a time", () => {
    expect(event("skiing 12 january")).toBe("Skiing | 2027-01-12 | 2027-01-13");
    expect(event("Noël chez Mamie le 25 décembre 2027")).toBe(
      "Noël chez Mamie | 2027-12-25 | 2027-12-26",
    );
    expect(event("holiday 1er août")).toBe("Holiday | 2027-08-01 | 2027-08-02");
    expect(event("trip in 2 weeks")).toBe("Trip | 2027-01-13 | 2027-01-14");
    expect(event("bin day after tomorrow")).toBe("Bin | 2027-01-01 | 2027-01-02");
  });
  it("reads dates as Europe writes them, this year or the next", () => {
    expect(event("tax 31/12")).toBe("Tax | 2026-12-31 | 2027-01-01");
    expect(event("tax 5.1. 9h")).toBe("Tax | 2027-01-05 09:00 | 2027-01-05 10:00");
    expect(event("tax 29/12")).toBe("Tax | 2027-12-29 | 2027-12-30");
    expect(event("tax 2027-02-03")).toBe("Tax | 2027-02-03 | 2027-02-04");
    expect(event("visit March 5, 2027 10:15")).toBe("Visit | 2027-03-05 10:15 | 2027-03-05 11:15");
    expect(event("tax 31/2")).toBeNull();
  });
  it("means what is still to come", () => {
    expect(event("standup wednesday 9:00")).toBe("Standup | 2027-01-06 09:00 | 2027-01-06 10:00");
    expect(event("standup wednesday 11:00")).toBe("Standup | 2026-12-30 11:00 | 2026-12-30 12:00");
    expect(event("standup next wednesday 11:00")).toBe(
      "Standup | 2027-01-06 11:00 | 2027-01-06 12:00",
    );
    expect(event("call 9:00")).toBe("Call | 2026-12-31 09:00 | 2026-12-31 10:00");
    expect(event("call 18h")).toBe("Call | 2026-12-30 18:00 | 2026-12-30 19:00");
  });
  it("keeps the hour across a change of clocks", () => {
    // The last Sundays of March and October, where clocks change in Europe.
    expect(event("brunch 28/3/2027 11:00")).toBe("Brunch | 2027-03-28 11:00 | 2027-03-28 12:00");
    expect(event("brunch 31/10/2027")).toBe("Brunch | 2027-10-31 | 2027-11-01");
  });
  it("leaves alone what isn't clear", () => {
    for (const line of [
      "tomorrow",
      "14:00",
      "dentist",
      "budget 2026",
      "photos of may",
      "room 25:00",
      "sundays",
      "iPhone 15",
      "mon frère",
      "",
    ])
      expect(event(line), line).toBeNull();
  });
  it("says when it may as well be a search", () => {
    const sure = (line: string) => {
      const r = parseQuickAdd(line, NOW);
      return r?.kind === "event" && r.sure;
    };
    expect(sure("photos 12 may")).toBe(false);
    expect(sure("new event photos 12 may")).toBe(true);
    expect(sure("dentist tomorrow")).toBe(true);
  });
});

describe("tasks", () => {
  /** "Name | when", with the time when the line has one. */
  const task = (line: string) => {
    const r = parseTaskLine(line, NOW);
    return [r.title, r.due && show(r.due).slice(0, r.timed ? 16 : 10)].filter(Boolean).join(" | ");
  };
  it("takes the day and the time out of the name", () => {
    expect(task("Call the plumber tomorrow 14:00")).toBe("Call the plumber | 2026-12-31 14:00");
    expect(task("appeler Léa demain à 9h30")).toBe("appeler Léa | 2026-12-31 09:30");
    expect(task("Taxes le 31 mars")).toBe("Taxes | 2027-03-31");
    expect(task("Water plants in 3 days")).toBe("Water plants | 2027-01-02");
    expect(task("Bins Wednesday 9:00")).toBe("Bins | 2027-01-06 09:00");
    expect(task("Call mum 18h")).toBe("Call mum | 2026-12-30 18:00");
  });
  it("leaves other lines as they are", () => {
    expect(task("  Add a  shelf ")).toBe("Add a shelf");
    expect(task("Demain")).toBe("Demain");
    expect(task("Meet on 31.02.")).toBe("Meet on 31.02.");
    expect(task("Buy 3 lamps")).toBe("Buy 3 lamps");
  });
});
