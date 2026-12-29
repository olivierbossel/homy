import { describe, expect, it } from "vitest";
import { sharedUrl } from "./file-shares";

describe("sharedUrl", () => {
  it("leads to an album of a link and to its photos", () => {
    expect(sharedUrl("https://h.example/", "tok", "album", { album: "a1", grant: "g" })).toBe(
      "https://h.example/api/s/tok/album?album=a1&grant=g",
    );
    expect(sharedUrl("", "tok", "photos/p1/file", { grant: null, download: true })).toBe(
      "/api/s/tok/photos/p1/file?download=true",
    );
  });
});
