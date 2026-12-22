import { describe, expect, it } from "vitest";
import { type Album, albumOptions, albumTrail, patternNames, topAlbums } from "./photos";

const album = (id: string, name: string, parent_id: string | null = null): Album => ({
  id,
  name,
  parent_id,
  owner_id: null,
  photo_count: 0,
  album_count: 0,
  cover_id: null,
  created_at: "2026-01-01T00:00:00Z",
});

describe("album tree", () => {
  const albums = [
    album("t", "Trips"),
    album("y", "2026", "t"),
    album("m", "12", "y"),
    album("o", "Orphan", "hidden"),
  ];

  it("finds the top albums, including those whose parent is hidden", () => {
    expect(topAlbums(albums).map((a) => a.id)).toEqual(["t", "o"]);
  });

  it("walks from the top down", () => {
    expect(albumTrail(albums, "m").map((a) => a.name)).toEqual(["Trips", "2026", "12"]);
    expect(albumTrail(albums, "nope")).toEqual([]);
    expect(albumOptions(albums).map((o) => o.path)).toEqual([
      "Trips",
      "Trips › 2026",
      "Trips › 2026 › 12",
      "Orphan",
    ]);
  });
});

describe("patternNames", () => {
  const d = new Date(2026, 2, 7);
  it("expands the date tokens", () => {
    expect(patternNames("%year/%month", d, "en")).toEqual(["2026", "03"]);
    expect(patternNames("%year/%month_name", d, "fr")).toEqual(["2026", "Mars"]);
    expect(patternNames("Trip %year/ /%day", d, "en")).toEqual(["Trip 2026", "07"]);
  });
});
