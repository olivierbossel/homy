import { describe, expect, it } from "vitest";
import { davUrl, normalizeReminders, reminderParts } from "./calendar";

describe("reminders", () => {
  it("splits minutes into the largest whole unit", () => {
    expect(reminderParts(0)).toEqual({ count: 0, unit: "minutes" });
    expect(reminderParts(15)).toEqual({ count: 15, unit: "minutes" });
    expect(reminderParts(90)).toEqual({ count: 90, unit: "minutes" });
    expect(reminderParts(120)).toEqual({ count: 2, unit: "hours" });
    expect(reminderParts(1440)).toEqual({ count: 1, unit: "days" });
    expect(reminderParts(20160)).toEqual({ count: 2, unit: "weeks" });
  });

  it("normalizes like the server", () => {
    expect(normalizeReminders([60, 15, 60, -1, 50000, 0])).toEqual([0, 15, 60]);
    expect(normalizeReminders([1, 2, 3, 4, 5, 6])).toEqual([1, 2, 3, 4, 5]);
  });
});

describe("davUrl", () => {
  it("points at /dav/", () => {
    expect(davUrl("https://homy.example/")).toBe("https://homy.example/dav/");
    expect(davUrl("http://localhost:8787")).toBe("http://localhost:8787/dav/");
  });
});
