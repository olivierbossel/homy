import { describe, expect, it } from "vitest";
import {
  type BrowsedListing,
  childFolder,
  mailListing,
  parentFolder,
  startAt,
} from "./folder-browser";

const tree: Record<string, string[]> = { "": ["photo"], photo: ["photo/2019"], "photo/2019": [] };
const list = async (path: string): Promise<BrowsedListing> => {
  const found = tree[path];
  if (!found) throw new Error("not found");
  return { path, crumbs: [], folders: found.map((p) => ({ name: p, path: p })) };
};

describe("folder paths", () => {
  it("goes up and down", () => {
    expect(parentFolder("photo/2019/")).toBe("photo");
    expect(parentFolder("photo")).toBe("");
    expect(parentFolder("/srv")).toBe("");
    expect(childFolder("", " New ")).toBe("New");
    expect(childFolder("/srv/nas", "New")).toBe("/srv/nas/New");
  });
});

describe("where the explorer opens", () => {
  it("shows the current folder among its neighbours", async () => {
    const s = await startAt(list, "/photo/2019/");
    expect([s.listing.path, s.selected]).toEqual(["photo", "photo/2019"]);
  });
  it("starts at the top for a folder that isn't there", async () => {
    for (const value of ["", "/", "Homy", "gone/deep"]) {
      const s = await startAt(list, value);
      expect([s.listing.path, s.selected]).toEqual(["", null]);
    }
  });
});

describe("mail folders", () => {
  const all = [
    { name: "INBOX", path: "INBOX", parent: null, selectable: true },
    { name: "Maison", path: "Maison", parent: null, selectable: false },
    { name: "Reçus", path: "Maison/Reçus", parent: "Maison", selectable: true },
  ];
  it("lists one level", () => {
    const top = mailListing(all, "");
    expect(top.selectable).toBe(false);
    expect(top.folders.map((f) => [f.name, f.leaf])).toEqual([
      ["INBOX", true],
      ["Maison", false],
    ]);
    const maison = mailListing(all, "Maison");
    expect(maison.selectable).toBe(false);
    expect(maison.crumbs).toEqual([{ name: "Maison", path: "Maison" }]);
    expect(maison.folders.map((f) => f.path)).toEqual(["Maison/Reçus"]);
  });
});
