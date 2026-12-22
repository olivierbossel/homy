import { describe, expect, it } from "vitest";
import { mergeFolders, type PhoneFolder } from "./phone-backup";

const phone: PhoneFolder[] = [
  { id: "shots", name: "Screenshots", count: 40, kind: "smart" },
  { id: "trip", name: "Lisbon", count: 12, kind: "album" },
  { id: "all", name: "Recents", count: 900, kind: "library" },
  { id: "pets", name: "Pets", count: 30, kind: "album" },
];

describe("mergeFolders", () => {
  it("starts with the whole library on, to the timeline, in the chosen space", () => {
    const out = mergeFolders(phone, [], "family");
    expect(out.map((f) => f.folder_id)).toEqual(["all", "pets", "trip", "shots"]);
    expect(out.map((f) => f.enabled)).toEqual([true, false, false, false]);
    expect(out[0]).toMatchObject({
      album_id: null,
      space: "family",
      pattern: null,
      item_count: 900,
    });
  });

  it("keeps the rules set, and adds new albums off", () => {
    const out = mergeFolders(phone, [
      {
        folder_id: "trip",
        name: "Lisbon",
        enabled: true,
        album_id: "a1",
        space: "family",
        pattern: "%year",
        item_count: 3,
      },
    ]);
    const trip = out.find((f) => f.folder_id === "trip");
    expect(trip).toMatchObject({ enabled: true, album_id: "a1", pattern: "%year", item_count: 12 });
    expect(out.find((f) => f.folder_id === "all")?.enabled).toBe(false);
  });
});
