import { describe, expect, it } from "vitest";
import {
  type CalendarEvent,
  type CopiedEvent,
  davUrl,
  normalizeReminders,
  pastedEvent,
  reminderParts,
} from "./calendar";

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

describe("pastedEvent", () => {
  const local = (at: string) => new Date(at).toISOString();
  const event = {
    title: "Dentist",
    location: "Main street 1",
    notes: "Bring the card",
    reminders: [15],
    meeting_url: "https://meet.example/x",
    rrule: "FREQ=WEEKLY",
    guests: [{ email: "ana@example.com" }],
    calendar_id: "read-only",
  } as unknown as CalendarEvent;
  const copy = (from: string, to: string, allDay = false): CopiedEvent => ({
    event,
    occurrence: {
      starts_at: local(from),
      ends_at: local(to),
      all_day: allDay,
      date: "2026-06-10",
      end_date: allDay ? "2026-06-12" : "2026-06-10",
    },
  });
  const timed = copy("2026-06-10T10:15", "2026-06-10T11:45");

  it("goes to the time pointed at, as long as the original", () => {
    expect(pastedEvent(timed, "2026-06-18T14:30", "mine")).toMatchObject({
      starts_at: local("2026-06-18T14:30"),
      ends_at: local("2026-06-18T16:00"),
      all_day: false,
    });
  });

  it("keeps its time on a day", () => {
    expect(pastedEvent(timed, "2026-06-18", "mine")).toMatchObject({
      starts_at: local("2026-06-18T10:15"),
      ends_at: local("2026-06-18T11:45"),
    });
  });

  it("keeps an all-day event all day, over as many days", () => {
    const camp = copy("2026-06-10T00:00", "2026-06-13T00:00", true);
    expect(pastedEvent(camp, "2026-06-18T14:30", "mine")).toMatchObject({
      starts_at: local("2026-06-18T00:00"),
      ends_at: local("2026-06-21T00:00"),
      all_day: true,
    });
  });

  it("keeps the details, but not the repeat nor the guests", () => {
    const e = pastedEvent(timed, "2026-06-18", "mine");
    expect(e).toMatchObject({
      title: "Dentist",
      location: "Main street 1",
      notes: "Bring the card",
      reminders: [15],
      meeting_url: "https://meet.example/x",
      rrule: null,
      calendar_id: "mine",
    });
    expect(e.guests).toBeUndefined();
  });

  it("goes to the member's own space without a calendar to write to", () => {
    const e = pastedEvent(timed, "2026-06-18", undefined);
    expect(e.space).toBe("mine");
    expect(e.calendar_id).toBeUndefined();
  });
});
