import { describe, expect, it } from "vitest";
import { prizeDraft, readPrize } from "./rewards";

describe("prizes", () => {
  it("reads money or words, and says when something is missing", () => {
    expect(readPrize({ kind: "none", text: "5" }, "CHF")).toBeNull();
    expect(readPrize({ kind: "money", text: "5.50" }, "CHF")).toEqual({ amount_minor: 550 });
    expect(readPrize({ kind: "money", text: "0" }, "CHF")).toBeUndefined();
    expect(readPrize({ kind: "words", text: " Cinema " }, "CHF")).toEqual({ prize: "Cinema" });
    expect(readPrize({ kind: "words", text: " " }, "CHF")).toBeUndefined();
  });

  it("starts from the prize there is", () => {
    expect(prizeDraft(550, null)).toEqual({ kind: "money", text: "5.5" });
    expect(prizeDraft(null, "Cinema")).toEqual({ kind: "words", text: "Cinema" });
    expect(prizeDraft(0, null).kind).toBe("none");
  });
});
