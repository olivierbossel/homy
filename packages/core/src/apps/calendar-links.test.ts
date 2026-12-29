import { describe, expect, it } from "vitest";
import { calendarShareUrl, sharedCalendarsUrl } from "./calendar-links";

describe("links to calendars", () => {
  it("open at the public address, else where the app is", () => {
    expect(calendarShareUrl({ url: "https://h.ch/k/x", token: "x" }, "http://a")).toBe(
      "https://h.ch/k/x",
    );
    expect(calendarShareUrl({ url: null, token: "x" }, "http://a/")).toBe("http://a/k/x");
  });

  it("carry the grant and the days to the API", () => {
    expect(
      sharedCalendarsUrl("http://a/", "x", "events", {
        grant: "g",
        from: "2026-12-01",
        to: "2026-12-31",
      }),
    ).toBe("http://a/api/k/x/events?grant=g&from=2026-12-01&to=2026-12-31");
    expect(sharedCalendarsUrl("", "x", "", { grant: null })).toBe("/api/k/x");
  });
});
