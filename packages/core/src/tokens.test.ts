import { describe, expect, it } from "vitest";
import { filterTokens, insertToken, tokenAt } from "./tokens";

/** The text and caret of `Bills/{ye|`. */
const at = (s: string): [string, number] => [s.replace("|", ""), s.indexOf("|")];

describe("tokenAt", () => {
  it("finds the token being written", () => {
    expect(tokenAt(...at("{|"))).toEqual({ start: 0, end: 1, query: "" });
    expect(tokenAt(...at("Bills/{ye|"))).toEqual({ start: 6, end: 9, query: "ye" });
    expect(tokenAt(...at("{person}/{y|/Scans"))).toEqual({ start: 9, end: 11, query: "y" });
  });

  it("takes in the end of a closed token, not the text after an open one", () => {
    expect(tokenAt(...at("{ye|ar}/A"))).toEqual({ start: 0, end: 6, query: "ye" });
    expect(tokenAt(...at("{|}"))).toEqual({ start: 0, end: 2, query: "" });
    expect(tokenAt(...at("{|Bills"))).toEqual({ start: 0, end: 1, query: "" });
    expect(tokenAt(...at("{|{year}"))).toEqual({ start: 0, end: 1, query: "" });
  });

  it("is null outside of a token", () => {
    expect(tokenAt(...at("|{year}"))).toBeNull();
    expect(tokenAt(...at("{year}|"))).toBeNull();
    expect(tokenAt(...at("Bills|"))).toBeNull();
    expect(tokenAt(...at("{ye/Bills|"))).toBeNull();
  });
});

describe("filterTokens", () => {
  const tokens = [
    { name: "year", label: "Année du document" },
    { name: "issuer", label: "Qui l’a envoyé" },
  ];
  it("matches names and labels, whatever the case and accents", () => {
    const names = (q: string) => filterTokens(tokens, q).map((x) => x.name);
    expect(names("")).toEqual(["year", "issuer"]);
    expect(names("YE")).toEqual(["year"]);
    expect(names("annee")).toEqual(["year"]);
    expect(names("envoyé")).toEqual(["issuer"]);
    expect(names("month")).toEqual([]);
  });
});

describe("insertToken", () => {
  it("replaces what was written and puts the caret after the token", () => {
    const insert = (s: string) => {
      const [text, caret] = at(s);
      const r = insertToken(text, tokenAt(text, caret) ?? { start: caret, end: caret }, "year");
      return `${r.text.slice(0, r.caret)}|${r.text.slice(r.caret)}`;
    };
    expect(insert("Bills/{|")).toBe("Bills/{year}|");
    expect(insert("Bills/{ye|}/Scans")).toBe("Bills/{year}|/Scans");
    expect(insert("{|Bills")).toBe("{year}|Bills");
    expect(insert("Bills |")).toBe("Bills {year}|");
  });
});
