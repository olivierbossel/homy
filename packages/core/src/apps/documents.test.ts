import { describe, expect, it } from "vitest";
import {
  cleanTag,
  type Folder,
  findTags,
  folderPath,
  highlightSnippet,
  scanCornersValid,
} from "./documents";

describe("tags", () => {
  it("are written as the server keeps them", () => {
    expect(cleanTag("  # Impôts ")).toBe("impôts");
    expect(cleanTag("é".repeat(50))).toBe("é".repeat(40));
    expect(cleanTag(" # ")).toBe("");
  });

  it("are found by the start of a word, whatever the accents, in their order", () => {
    const tags = ["vaccination", "impôts", "carte d'impot", "santé"].map((tag) => ({
      tag,
      count: 1,
    }));
    const found = (q: string) => findTags(tags, q).map((x) => x.tag);
    expect(found("#IMPO")).toEqual(["impôts", "carte d'impot"]);
    expect(found("ccin")).toEqual([]);
    expect(found(" ")).toHaveLength(4);
  });
});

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

describe("folderPath", () => {
  const f = (id: string, name: string, parent_id: string | null) =>
    ({ id, name, parent_id, document_count: 0 }) as unknown as Folder;
  const folders = [f("a", "Finance", null), f("b", "Taxes", "a"), f("c", "2026", "b")];

  it("joins a folder's ancestors", () => {
    expect(folderPath(folders, "c")).toBe("Finance/Taxes/2026");
    expect(folderPath(folders, "a")).toBe("Finance");
  });

  it("is empty for no folder or one it doesn't know", () => {
    expect(folderPath(folders, null)).toBe("");
    expect(folderPath(folders, "zz")).toBe("");
  });

  it("stops on a cycle in a stale list", () => {
    const loop = [f("x", "X", "y"), f("y", "Y", "x")];
    expect(folderPath(loop, "x").split("/").length).toBe(32);
  });
});
