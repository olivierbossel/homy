import { describe, expect, it } from "vitest";
import { NOTHING_PICKED, type Picked, type SelectHow, selectItems } from "./selection";

const order = ["a", "b", "c", "d", "e", "f"];

/** The selection after these clicks, in the order shown. */
const picks = (clicks: [string, SelectHow][], start: Picked = NOTHING_PICKED, list = order) => {
  const end = clicks.reduce((s, [id, how]) => selectItems(list, s, id, how), start);
  return { selected: [...end.selected].sort().join(""), anchor: end.anchor };
};

describe("selectItems", () => {
  it("selects one, toggles and ranges", () => {
    expect(picks([["b", "only"]])).toEqual({ selected: "b", anchor: "b" });
    const range: [string, SelectHow][] = [
      ["b", "only"],
      ["d", "range"],
    ];
    expect(picks(range)).toEqual({ selected: "bcd", anchor: "b" });
    expect(picks([...range, ["c", "toggle"]])).toEqual({ selected: "bd", anchor: "c" });
    expect(picks([...range, ["a", "range"]])).toEqual({ selected: "ab", anchor: "b" });
    // Select mode takes over a range made before it.
    expect(picks([...range, ["c", "extend"]])).toEqual({ selected: "bc", anchor: "b" });
  });

  it("extends in both directions and keeps what was picked", () => {
    const two: [string, SelectHow][] = [
      ["a", "toggle"],
      ["c", "toggle"],
    ];
    expect(picks([...two, ["e", "extend"]])).toEqual({ selected: "acde", anchor: "c" });
    expect(
      picks([
        ["f", "toggle"],
        ["c", "toggle"],
        ["a", "extend"],
      ]),
    ).toEqual({ selected: "abcf", anchor: "c" });
  });

  it("moves the end of the range: back, further, and to the other side", () => {
    const range: [string, SelectHow][] = [
      ["b", "toggle"],
      ["f", "extend"],
    ];
    expect(picks(range).selected).toBe("bcdef");
    expect(picks([...range, ["d", "extend"]])).toEqual({ selected: "bcd", anchor: "b" });
    expect(picks([...range, ["d", "extend"], ["e", "extend"]]).selected).toBe("bcde");
    expect(picks([...range, ["a", "extend"]]).selected).toBe("ab");
    expect(picks([...range, ["b", "extend"]]).selected).toBe("b");
  });

  it("keeps what was picked before the range, inside it too", () => {
    const range: [string, SelectHow][] = [
      ["e", "toggle"],
      ["a", "toggle"],
      ["f", "extend"],
    ];
    expect(picks([...range, ["b", "extend"]]).selected).toBe("abe");
    // An item picked by itself ends the range: the next one starts there.
    expect(picks([...range, ["c", "toggle"], ["d", "extend"]]).selected).toBe("abcdef");
  });

  it("picks the item alone when there is nowhere to start from", () => {
    expect(picks([["c", "extend"]])).toEqual({ selected: "c", anchor: "c" });
    // The last one picked was dropped again.
    expect(
      picks([
        ["a", "toggle"],
        ["a", "toggle"],
        ["c", "extend"],
      ]),
    ).toEqual({ selected: "c", anchor: "c" });
    // The anchor was removed from the list.
    expect(picks([["c", "extend"]], { selected: ["a"], anchor: "gone", ranged: [] })).toEqual({
      selected: "ac",
      anchor: "c",
    });
  });
});
