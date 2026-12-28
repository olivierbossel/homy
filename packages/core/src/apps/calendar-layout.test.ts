import { describe, expect, it } from "vitest";
import type { Occurrence } from "./calendar";
import {
  dragRange,
  isAllDay,
  layoutAllDay,
  layoutDay,
  shiftView,
  viewDays,
} from "./calendar-layout";

/** An item between two local times (`YYYY-MM-DDTHH:MM`). */
function item(id: string, from: string, to: string, more: Partial<Occurrence> = {}): Occurrence {
  return {
    id,
    kind: "event",
    all_day: false,
    date: from.slice(0, 10),
    end_date: to.slice(0, 10),
    starts_at: new Date(from).toISOString(),
    ends_at: new Date(to).toISOString(),
    ...more,
  } as Occurrence;
}

const DAY = "2026-12-30";
const at = (id: string, from: string, to: string) => item(id, `${DAY}T${from}`, `${DAY}T${to}`);
const lanes = (items: Occurrence[]) =>
  Object.fromEntries(layoutDay(items, DAY).map((p) => [p.item.id, `${p.lane}/${p.lanes}`]));

describe("dragRange", () => {
  const h = 60;
  it("goes down from the half hour where it began, by quarters", () => {
    expect(dragRange(14 * h + 10, 15 * h + 20)).toEqual({ start: 14 * h, end: 15 * h + 30 });
    expect(dragRange(14 * h + 10, 15 * h + 40)).toEqual({ start: 14 * h, end: 15 * h + 45 });
  });
  it("goes up, and keeps the half hour where it began", () => {
    expect(dragRange(14 * h + 10, 12 * h + 50)).toEqual({ start: 12 * h + 45, end: 14 * h + 30 });
  });
  it("is never shorter than half an hour", () => {
    expect(dragRange(14 * h + 2, 14 * h + 8)).toEqual({ start: 14 * h, end: 14 * h + 30 });
  });
  it("stays in the day", () => {
    expect(dragRange(23 * h, 26 * h)).toEqual({ start: 23 * h, end: 24 * h });
    expect(dragRange(1 * h, -50)).toEqual({ start: 0, end: 1 * h + 30 });
    expect(dragRange(24 * h, 24 * h)).toEqual({ start: 23 * h + 30, end: 24 * h });
  });
});

describe("viewDays and shiftView", () => {
  it("shows a week from Monday, across months and years", () => {
    const week = viewDays("week", "2027-01-01");
    expect(week[0]).toBe("2026-12-28");
    expect(week[6]).toBe("2027-01-03");
    expect(viewDays("week", "2027-01-03")).toEqual(week);
    expect(viewDays("day", DAY)).toEqual([DAY]);
    const month = viewDays("month", DAY);
    expect([month.length, month[0]]).toEqual([42, "2026-11-30"]);
  });

  it("moves by a day, a week or a month", () => {
    expect(shiftView("day", "2026-12-31", 1)).toBe("2027-01-01");
    expect(shiftView("week", "2026-12-30", -1)).toBe("2026-12-23");
    expect(shiftView("month", "2026-01-31", 1)).toBe("2026-02-01");
  });
});

describe("layoutDay", () => {
  it("gives overlapping events a lane each, and others the full width", () => {
    expect(
      lanes([
        at("a", "09:00", "11:00"),
        at("b", "10:00", "12:00"),
        at("c", "11:00", "13:00"),
        at("d", "14:00", "15:00"),
      ]),
    ).toEqual({ a: "0/2", b: "1/2", c: "0/2", d: "0/1" });
  });

  it("makes room for a short event, also at the end of the day", () => {
    expect(lanes([at("a", "09:00", "09:05"), at("b", "09:10", "10:00")])).toEqual({
      a: "0/2",
      b: "1/2",
    });
    const [late] = layoutDay([at("z", "23:50", "23:55")], DAY);
    expect([late?.start, late?.end]).toEqual([1410, 1440]);
  });

  it("cuts an event at midnight", () => {
    const party = item("p", "2026-12-30T22:00", "2026-12-31T02:00");
    expect(layoutDay([party], DAY)[0]).toMatchObject({ start: 1320, end: 1440 });
    expect(layoutDay([party], "2026-12-31")[0]).toMatchObject({ start: 0, end: 120 });
    expect(layoutDay([party], "2027-01-01")).toEqual([]);
  });

  it("leaves all-day items out", () => {
    const trip = item("t", "2026-12-29T18:00", "2026-12-31T10:00");
    const bill = item("b", `${DAY}T00:00`, `${DAY}T00:00`, { kind: "invoice", all_day: true });
    expect([trip, bill].map(isAllDay)).toEqual([true, true]);
    expect(layoutDay([trip, bill], DAY)).toEqual([]);
  });
});

describe("layoutAllDay", () => {
  it("keeps items in one piece, cut to the days shown, in few rows", () => {
    const days = viewDays("week", DAY);
    const long = (id: string, from: string, to: string) =>
      item(id, `${from}T00:00`, `${to}T00:00`, { all_day: true });
    const spans = layoutAllDay(
      [
        long("camp", "2026-12-20", "2026-12-29"),
        long("bins", "2026-12-28", "2026-12-28"),
        long("ski", "2026-12-30", "2027-01-08"),
        long("later", "2027-01-08", "2027-01-08"),
      ],
      days,
    );
    expect(spans.map((s) => [s.item.id, s.from, s.span, s.row])).toEqual([
      ["camp", 0, 2, 0],
      ["bins", 0, 1, 1],
      ["ski", 2, 5, 0],
    ]);
  });
});
