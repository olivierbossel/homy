import { describe, expect, it } from "vitest";
import {
  type Album,
  albumOptions,
  albumTrail,
  findAlbums,
  formatDuration,
  isPhotoFile,
  pairLivePhotos,
  patternNames,
  photoFacts,
  topAlbums,
} from "./photos";

const album = (id: string, name: string, parent_id: string | null = null): Album => ({
  id,
  name,
  parent_id,
  space_id: "family-space",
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

  it("finds albums by the words of their path, their own name first", () => {
    const many = [
      album("i", "Italie"),
      album("g1", "Été en Grèce", "i"),
      album("g", "Grèce"),
      album("n", "Naxos", "g"),
    ];
    const names = (q: string) => findAlbums(many, q).map((o) => o.album.name);
    expect(names(" ")).toEqual(["Italie", "Été en Grèce", "Grèce", "Naxos"]);
    expect(names("grece")).toEqual(["Grèce", "Été en Grèce", "Naxos"]);
    expect(names("nax GRE")).toEqual(["Naxos"]);
    expect(names("rece")).toEqual([]);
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

describe("videos", () => {
  const f = (name: string, type = "") => ({ name, type });

  it("takes videos, also without a type", () => {
    expect(isPhotoFile(f("clip.MOV"))).toBe(true);
    expect(isPhotoFile(f("clip.mp4", "video/mp4"))).toBe(true);
    expect(isPhotoFile(f("song.mp3", "audio/mpeg"))).toBe(false);
  });

  it("pairs a Live Photo's still and motion", () => {
    const files = [f("IMG_1.HEIC"), f("IMG_1.MOV"), f("IMG_2.JPG", "image/jpeg"), f("clip.mov")];
    expect(pairLivePhotos(files).map((p) => [p.file.name, p.motion?.name ?? null])).toEqual([
      ["IMG_1.HEIC", "IMG_1.MOV"],
      ["IMG_2.JPG", null],
      ["clip.mov", null],
    ]);
  });

  it("formats durations", () => {
    expect(formatDuration(7400)).toBe("0:07");
    expect(formatDuration(750_000)).toBe("12:30");
    expect(formatDuration(3_723_000)).toBe("1:02:03");
  });
});

describe("photoFacts", () => {
  const photo = { place_city: "Lisbon", taken_at: "2026-05-12T10:00:00Z" };

  it("says where, when and who", () => {
    expect(photoFacts(photo, ["Anna", "Léo", "Anna"], "en-GB")).toEqual({
      when: "Lisbon, 12 May 2026",
      people: "Anna and Léo",
    });
    expect(photoFacts(photo, ["Anna", "Léo"], "fr")).toEqual({
      when: "Lisbon, 12 mai 2026",
      people: "Anna et Léo",
    });
  });

  it("says nothing when only the date is known", () => {
    expect(photoFacts({ ...photo, place_city: null }, [], "en")).toBeNull();
    expect(photoFacts({ place_city: null, taken_at: null }, ["Anna"], "en")).toEqual({
      when: "",
      people: "Anna",
    });
  });
});
