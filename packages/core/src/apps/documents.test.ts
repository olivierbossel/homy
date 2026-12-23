import { describe, expect, it } from "vitest";
import { highlightSnippet, scanCornersValid } from "./documents";

describe("highlightSnippet", () => {
  it("marks words that start with a query word", () => {
    expect(highlightSnippet("En cas de résiliation, le préavis", "Résil préavis")).toEqual([
      { text: "En cas de ", match: false },
      { text: "résiliation", match: true },
      { text: ", le ", match: false },
      { text: "préavis", match: true },
    ]);
  });

  it("leaves a snippet alone without query words", () => {
    expect(highlightSnippet("Bail", "  !! ")).toEqual([{ text: "Bail", match: false }]);
  });

  it("does not mark words that only contain a query word", () => {
    expect(highlightSnippet("contrat sous-contrat", "contr")).toEqual([
      { text: "contrat", match: true },
      { text: " sous-", match: false },
      { text: "contrat", match: true },
    ]);
  });
});

describe("scanCornersValid", () => {
  const [tl, tr, br, bl] = [
    { x: 0.1, y: 0.1 },
    { x: 0.9, y: 0.15 },
    { x: 0.85, y: 0.9 },
    { x: 0.1, y: 0.95 },
  ] as const;
  const page = [tl, tr, br, bl];

  it("accepts a convex page, clockwise from the top left", () => {
    expect(scanCornersValid(page)).toBe(true);
  });

  it("refuses crossed, counter-clockwise, outside or missing corners", () => {
    expect(scanCornersValid([tl, br, tr, bl])).toBe(false);
    expect(scanCornersValid([...page].reverse())).toBe(false);
    expect(scanCornersValid([{ x: -0.1, y: 0 }, tr, br, bl])).toBe(false);
    expect(scanCornersValid(page.slice(0, 3))).toBe(false);
  });
});
