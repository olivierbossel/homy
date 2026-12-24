import { describe, expect, it } from "vitest";
import { lensOf } from "./spaces";

const spaces = [{ id: "family" }, { id: "mine" }, { id: "parents" }];

describe("lensOf", () => {
  it("shows every space until the member hides some", () => {
    const lens = lensOf(spaces, { hidden: [], focus: null });
    expect(lens.shown).toEqual(spaces);
    expect(lens.hidden).toEqual([]);
    expect(lens.focus).toBeNull();
  });

  it("leaves hidden spaces out and keeps a shown focus", () => {
    const lens = lensOf(spaces, { hidden: ["parents"], focus: "mine" });
    expect(lens.shown.map((s) => s.id)).toEqual(["family", "mine"]);
    expect(lens.hidden).toEqual(["parents"]);
    expect(lens.focus).toBe("mine");
  });

  it("drops a focus that is hidden or gone, and ids of spaces no longer seen", () => {
    expect(lensOf(spaces, { hidden: ["parents"], focus: "parents" }).focus).toBeNull();
    expect(lensOf(spaces, { hidden: [], focus: "left" }).focus).toBeNull();
    expect(lensOf(spaces, { hidden: ["left"], focus: null }).hidden).toEqual([]);
  });

  it("shows everything when every space is hidden", () => {
    const lens = lensOf(spaces, { hidden: ["family", "mine", "parents"], focus: null });
    expect(lens.shown).toEqual(spaces);
    expect(lens.hidden).toEqual([]);
  });
});
