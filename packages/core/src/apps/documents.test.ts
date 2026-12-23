import { describe, expect, it } from "vitest";
import { highlightSnippet } from "./documents";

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
