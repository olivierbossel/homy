import { describe, expect, it } from "vitest";
import {
  sectionsOf,
  timelineDates,
  timelineLayout,
  timelineSectionAt,
  timelineTop,
  timelineWindow,
} from "./photo-timeline";

const sizes = { columns: 4, width: 430, gap: 10, heading: 32, between: 24 };
const sections = [
  { key: "2024-07", count: 9 },
  { key: "2024-05", count: 4 },
  { key: "2019-12", count: 1 },
];

describe("timelineLayout", () => {
  it("gives every section its height from its number of photos", () => {
    const l = timelineLayout(sections, sizes);
    expect(l.cell).toBe(100);
    // 3 rows, 1 row, 1 row; a title each; the last row has no gap under it.
    expect(l.sections.map((s) => [s.top, s.height, s.from])).toEqual([
      [0, 352, 0],
      [376, 132, 9],
      [532, 132, 13],
    ]);
    expect(l.height).toBe(664);
  });

  it("copes with nothing, one photo and any number of columns", () => {
    expect(timelineLayout([], sizes)).toMatchObject({ height: 0, sections: [] });
    for (const columns of [2, 3, 4, 6, 8]) {
      const l = timelineLayout([{ key: "", count: 1 }], { ...sizes, columns });
      // Results without a title start at the top.
      expect(l.sections[0]).toMatchObject({ top: 0, body: 0 });
      expect(l.height).toBeCloseTo(l.cell);
    }
  });

  it("renders only the rows on screen", () => {
    const l = timelineLayout([{ key: "2024-07", count: 4000 }], sizes);
    const [s] = timelineWindow(l, 32 + 110 * 500, 32 + 110 * 505);
    expect(s).toMatchObject({ start: 2000, end: 2020, skip: 110 * 500 });
    expect(timelineWindow(l, 1e9, 1e9 + 1000)).toEqual([]);
  });

  it("covers every photo once when the window is the whole timeline", () => {
    const l = timelineLayout(sections, sizes);
    const all = timelineWindow(l, 0, l.height).flatMap((s) =>
      Array.from({ length: s.end - s.start }, (_, i) => s.start + i),
    );
    expect(all).toEqual(Array.from({ length: 14 }, (_, i) => i));
  });

  it("finds a photo's height, and the section at a height", () => {
    const l = timelineLayout(sections, sizes);
    expect(timelineTop(l, 0)).toBe(32);
    expect(timelineTop(l, 8)).toBe(252);
    expect(timelineTop(l, 13)).toBe(564);
    for (const i of [0, 8, 9, 13])
      expect(timelineSectionAt(l, timelineTop(l, i))?.from).toBeLessThanOrEqual(i);
    expect(timelineSectionAt(l, 370)?.key).toBe("2024-07");
    expect(timelineSectionAt(l, -50)?.key).toBe("2024-07");
  });
});

describe("timelineDates", () => {
  it("groups days into months and years, with where each starts", () => {
    expect(
      timelineDates([
        { key: "2024-07-14", count: 2 },
        { key: "2024-07-02", count: 3 },
        { key: "2024-05-01", count: 1 },
        { key: "2019-12-31", count: 4 },
      ]),
    ).toEqual([
      {
        year: "2024",
        months: [
          { key: "2024-07", count: 5, index: 0 },
          { key: "2024-05", count: 1, index: 5 },
        ],
      },
      { year: "2019", months: [{ key: "2019-12", count: 4, index: 6 }] },
    ]);
  });
});

describe("sectionsOf", () => {
  it("counts photos in order, by month", () => {
    const at = (day: string) => ({ taken_at: `${day}T12:00:00Z` });
    expect(sectionsOf([at("2024-07-20"), at("2024-07-02"), at("2024-05-11")], "month")).toEqual([
      { key: "2024-07", count: 2 },
      { key: "2024-05", count: 1 },
    ]);
    expect(sectionsOf([], "month")).toEqual([]);
  });
});
