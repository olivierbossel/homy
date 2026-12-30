import { describe, expect, it } from "vitest";
import { filterServerLog, parseServerLog } from "./server-log";

const lines = [
  "thread 'main' panicked",
  "2026-12-30T10:14:08.123456Z  INFO homy_api: listening, no ERROR here",
  "2026-12-30T10:14:09.123456Z  WARN homy_core: slow",
  "2026-12-30T10:14:10.123456Z ERROR homy_api: it broke",
  "  caused by: a disk",
  "DEBUG without a time",
];
const kept = (filter: "all" | "warnings" | "errors") =>
  filterServerLog(parseServerLog(lines), filter).map((l) => lines.indexOf(l.text));

describe("the server's log", () => {
  it("is filtered by level, with the lines that go on", () => {
    expect(kept("all")).toEqual([0, 1, 2, 3, 4, 5]);
    expect(kept("warnings")).toEqual([0, 2, 3, 4]);
    expect(kept("errors")).toEqual([0, 3, 4]);
  });
});
