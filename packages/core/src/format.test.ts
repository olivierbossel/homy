import { describe, expect, it } from "vitest";
import { daysUntil, formatMoney, parseMoney } from "./format";

describe("money", () => {
  it("formats minor units", () => {
    expect(formatMoney(118440, "CHF", "de-CH")).toMatch(/1.184\.40/);
    expect(formatMoney(500, "JPY", "en")).toContain("500");
  });
  it("parses common inputs", () => {
    expect(parseMoney("1'184.40")).toBe(118440);
    expect(parseMoney("1 184,40")).toBe(118440);
    expect(parseMoney("89.9")).toBe(8990);
    expect(parseMoney("CHF 12")).toBe(1200);
    expect(parseMoney("")).toBeNull();
  });
});

describe("dates", () => {
  it("counts calendar days", () => {
    const from = new Date(2026, 11, 22, 23, 0);
    expect(daysUntil(new Date(2026, 11, 23, 1, 0), from)).toBe(1);
    expect(daysUntil(new Date(2026, 11, 20), from)).toBe(-2);
  });
});
