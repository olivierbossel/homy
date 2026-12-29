import { describe, expect, it } from "vitest";
import { selectItems } from "./selection";

const order = ["a", "b", "c", "d", "e"];

describe("selectItems", () => {
  it("selects one, toggles and ranges", () => {
    let s = selectItems(order, [], null, "b", "only");
    expect(s).toEqual({ selected: ["b"], anchor: "b" });
    s = selectItems(order, s.selected, s.anchor, "d", "range");
    expect(s.selected).toEqual(["b", "c", "d"]);
    s = selectItems(order, s.selected, s.anchor, "c", "toggle");
    expect(s.selected).toEqual(["b", "d"]);
    s = selectItems(order, s.selected, "d", "a", "range");
    expect(s.selected).toEqual(["a", "b", "c", "d"]);
  });

  it("extends in both directions and keeps what was picked", () => {
    expect(selectItems(order, ["a", "c"], "c", "e", "extend")).toEqual({
      selected: ["a", "c", "d", "e"],
      anchor: "c",
    });
    expect(selectItems(order, ["e", "c"], "c", "a", "extend").selected.sort()).toEqual([
      "a",
      "b",
      "c",
      "e",
    ]);
  });

  it("picks the item alone when there is nowhere to start from", () => {
    expect(selectItems(order, [], null, "c", "extend")).toEqual({ selected: ["c"], anchor: "c" });
    // The last one picked was dropped again.
    expect(selectItems(order, [], "a", "c", "extend")).toEqual({ selected: ["c"], anchor: "c" });
    // The anchor was removed from the list.
    expect(selectItems(order, ["a"], "gone", "c", "extend")).toEqual({
      selected: ["a", "c"],
      anchor: "c",
    });
  });
});
