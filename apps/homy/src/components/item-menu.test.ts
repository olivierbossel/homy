import { describe, expect, it } from "vitest";
import { shownActions } from "./item-menu";

const labels = (actions: Parameters<typeof shownActions>[0]) =>
  shownActions(actions).map((a) => (a.separated ? `| ${a.label}` : a.label));

describe("the order of a menu", () => {
  it("keeps sharing in a part of its own, above what removes", () => {
    const menu = [
      { label: "Open" },
      { label: "Share…", share: true },
      { label: "Space: Family", share: true },
      false as const,
      { label: "Move to" },
      { label: "Delete", destructive: true },
      { label: "Get info", separated: true },
    ];
    const order = ["Open", "Move to", "| Get info", "| Share…", "Space: Family", "| Delete"];
    expect(labels(menu)).toEqual(order);
    // A menu made from another one stays the same.
    expect(labels(shownActions(menu))).toEqual(order);
  });

  it("draws no line above the first action", () => {
    expect(labels([{ label: "Share…", share: true }])).toEqual(["Share…"]);
  });

  it("leaves a menu without sharing as it is", () => {
    expect(labels([{ label: "Open" }, { label: "Delete", destructive: true }])).toEqual([
      "Open",
      "Delete",
    ]);
  });
});
