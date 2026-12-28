import { describe, expect, it } from "vitest";
import { columnName, csvSeparator, readCsv, writeCsv } from "./csv";

const roundTrip = (text: string, sep = ",") => writeCsv(readCsv(text, sep));

describe("CSV", () => {
  it("writes back what it read", () => {
    for (const text of [
      "a,b,c\n1,2,3\n",
      "a,b\n1,2",
      'name,note\nAna,"one, two"\n',
      'name,note\nAna,"two\nlines"\n',
      'say,"""hi"" she said"\n',
      '"a","b"\n"1","2"\n',
      "a,,c\n,,\n",
      "",
      "height,5'10\"\n",
    ])
      expect(roundTrip(text)).toBe(text);
  });

  it("reads quotes, separators and line breaks inside a field", () => {
    expect(readCsv('a;"b;c";"d ""e"""\n', ";").rows).toEqual([["a", "b;c", 'd "e"']]);
  });

  it("finds the separator", () => {
    expect(csvSeparator("a;b;c\n1,5;2;3\n4,5;5;6\n")).toBe(";");
    expect(csvSeparator("a,b\n1,2\n")).toBe(",");
    expect(csvSeparator("a\tb\n1\t2\n")).toBe("\t");
    expect(csvSeparator("one column\nonly\n")).toBe(",");
    expect(csvSeparator("a,b", "x.tsv")).toBe("\t");
  });

  it("names columns like a spreadsheet", () => {
    expect([0, 25, 26, 51, 52, 702].map(columnName)).toEqual(["A", "Z", "AA", "AZ", "BA", "AAA"]);
  });
});
