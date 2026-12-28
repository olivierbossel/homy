import { describe, expect, it } from "vitest";
import { countUse, matchScore, rankItems, type Uses } from "./palette";

const labels = (items: { label: string }[]) => items.map((i) => i.label);
const item = (label: string, more: { hint?: string; keywords?: string } = {}) => ({
  id: label,
  label,
  ...more,
});

describe("matchScore", () => {
  it("ignores case, accents and punctuation", () => {
    expect(matchScore("Réglages › Été", "reglages ete")).toBe(1);
    expect(matchScore("Budget", "BUD")).toBeGreaterThan(0.8);
  });
  it("wants every word of the query", () => {
    expect(matchScore("New event", "event new")).toBeGreaterThan(0);
    expect(matchScore("New event", "new contact")).toBe(0);
  });
  it("finds the inside of a word only from three letters", () => {
    expect(matchScore("Household", "ho")).toBeGreaterThan(0);
    expect(matchScore("Household", "se")).toBe(0);
    expect(matchScore("Household", "hold")).toBeGreaterThan(0);
  });
  it("matches nothing with nothing", () => {
    expect(matchScore("Budget", " ")).toBe(0);
    expect(matchScore("", "a")).toBe(0);
  });
});

describe("rankItems", () => {
  it("puts the closest name first", () => {
    const items = [item("Shared calendars"), item("Calendar settings"), item("Calendar")];
    expect(labels(rankItems(items, "calendar"))).toEqual([
      "Calendar",
      "Calendar settings",
      "Shared calendars",
    ]);
  });
  it("finds by place and by other words, after names", () => {
    const items = [
      item("Preferences", { keywords: "dark theme" }),
      item("Budget", { hint: "Money" }),
      item("Theme park"),
    ];
    expect(labels(rankItems(items, "money budget"))).toEqual(["Budget"]);
    expect(labels(rankItems(items, "theme"))).toEqual(["Theme park", "Preferences"]);
  });
  it("moves up what is used, but not over a better match", () => {
    const now = 1_000_000_000_000;
    const uses: Uses = { "New event": { n: 9, at: now }, Contacts: { n: 50, at: now } };
    const items = [item("New contact"), item("New event"), item("Contacts")];
    expect(labels(rankItems(items, "new", uses, now))).toEqual(["New event", "New contact"]);
    const two = [item("Contacts and books"), item("Contacts")];
    expect(
      labels(rankItems(two, "contacts", { "Contacts and books": { n: 1, at: now } }, now)),
    ).toEqual(["Contacts", "Contacts and books"]);
  });
  it("forgets old habits", () => {
    const now = 1_000_000_000_000;
    const uses: Uses = {
      "New event": { n: 5, at: now - 400 * 86_400_000 },
      "New contact": { n: 2, at: now },
    };
    expect(labels(rankItems([item("New event"), item("New contact")], "new", uses, now))[0]).toBe(
      "New contact",
    );
  });
});

describe("countUse", () => {
  it("counts, and keeps the most recent ones only", () => {
    let uses: Uses = {};
    for (let i = 0; i < 250; i++) uses = countUse(uses, `c${i}`, i);
    uses = countUse(uses, "c249", 300);
    expect(Object.keys(uses)).toHaveLength(200);
    expect(uses.c249).toEqual({ n: 2, at: 300 });
    expect(uses.c0).toBeUndefined();
  });
});
