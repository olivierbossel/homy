import { describe, expect, it } from "vitest";
import { addRecent, closest, contactText, mix, type Recent } from "./palette-search";

const recent = (id: string, title = id): Recent => ({ kind: "contact", id, title });

describe("closest", () => {
  const names = ["Marc Élan", "Elan Garage", "Anna"];
  it("keeps what matches, the closest first, whatever the accents", () => {
    expect(closest(names, "elan", (n) => n)).toEqual(["Elan Garage", "Marc Élan"]);
  });
  it("finds nothing in what isn't loaded", () => {
    expect(closest(undefined, "elan", (n: string) => n)).toEqual([]);
  });
});

describe("contactText", () => {
  const marc = {
    name: "Marc Dubois",
    organization: "Garage Moser",
    nickname: "",
    job_title: "",
    emails: [{ label: "home", value: "marc@example.com" }],
    phones: [{ label: "mobile", value: "+41 79 123 45 67" }],
    tags: ["club"],
  };
  it("finds a contact by any of its words, not by a likeness", () => {
    for (const q of ["moser", "marc@ex", "079 123", "79 123", "791234567", "club", "marc moser"])
      expect(closest([marc], q, contactText), q).toHaveLength(q === "079 123" ? 0 : 1);
    expect(closest([marc], "marc dupont", contactText)).toEqual([]);
  });
});

describe("mix", () => {
  it("takes from each list in turn", () => {
    expect(mix([1, 2, 3], [], [10], [20, 21])).toEqual([1, 10, 20, 2, 21, 3]);
  });
});

describe("addRecent", () => {
  it("puts an item first and only once, with its latest name", () => {
    const all = addRecent([recent("a"), recent("b", "Old")], recent("b", "New"));
    expect(all).toEqual([recent("b", "New"), recent("a")]);
  });
  it("tells kinds apart and forgets the oldest", () => {
    let all: Recent[] = [];
    for (let i = 0; i < 25; i++) all = addRecent(all, recent(String(i)));
    expect(all).toHaveLength(20);
    expect(all[0]?.id).toBe("24");
    all = addRecent(all, { kind: "bill", id: "24", title: "Bill" });
    expect(all.filter((r) => r.id === "24")).toHaveLength(2);
  });
});
