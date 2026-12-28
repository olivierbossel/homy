import { describe, expect, it } from "vitest";
import {
  codeLanguage,
  editorKind,
  type FilesTree,
  filesItems,
  filesPathChain,
  filesPlace,
  filesSelect,
  filesSpaceFolder,
  filesType,
  inFilesArea,
  parentFilesPath,
} from "./hooks/files";

const folder = (name: string, bytes: number, modified: string) => ({
  name,
  path: `shared/Photos/${name}`,
  kind: "date" as const,
  can_edit: true,
  modified_at: modified,
  files: 1,
  bytes,
  encrypted: false,
  storages: [null],
});
const file = (name: string, size: number, modified: string, mime = "image/jpeg") => ({
  id: name,
  item_id: name,
  name,
  path: `shared/Photos/${name}`,
  size,
  mime,
  encrypted: false,
  storage: null,
  kind: "photo" as const,
  created_at: modified,
  modified_at: modified,
  has_thumb: true,
  can_edit: true,
});
const tree: FilesTree = {
  path: "shared/Photos",
  kind: "app",
  can_edit: true,
  total_files: 4,
  total_bytes: 40,
  // Newest year first, as the server sends them.
  folders: [folder("2026", 5, "2026-01-01T00:00:00Z"), folder("2025", 30, "2025-01-01T00:00:00Z")],
  files: [file("b10.jpg", 1, "2026-03-01T00:00:00Z"), file("b9.jpg", 4, "2026-02-01T00:00:00Z")],
};

describe("files paths", () => {
  it("walks up and down", () => {
    expect(parentFilesPath("a/Files/b/c")).toBe("a/Files/b");
    expect(parentFilesPath("a/Files/b")).toBe("a/Files");
    expect(parentFilesPath("a/Files")).toBe("");
    expect(filesPathChain("a/Files/b")).toEqual(["", "a/Files", "a/Files/b"]);
    expect(filesPathChain("")).toEqual([""]);
  });

  it("takes a shared space as one step", () => {
    expect(filesSpaceFolder("spaces/Parents/Files/a.txt")).toBe("spaces/Parents");
    expect(filesSpaceFolder("shared/Files")).toBe("shared");
    expect(filesSpaceFolder("spaces")).toBe("");
    expect(parentFilesPath("spaces/Parents")).toBe("");
    expect(parentFilesPath("spaces/Parents/Files")).toBe("");
    expect(filesPathChain("spaces/Parents/Files/Trip")).toEqual([
      "",
      "spaces/Parents/Files",
      "spaces/Parents/Files/Trip",
    ]);
    expect(filesPathChain("spaces")).toEqual([""]);
  });

  it("opens only the Files area of a space", () => {
    expect(inFilesArea("shared/Files/a.txt")).toBe(true);
    expect(inFilesArea("shared/Files 2")).toBe(false);
    expect(inFilesArea("shared/Photos/2026")).toBe(false);
    expect(filesPlace("spaces/Parents/Files/Trip")).toBe("spaces/Parents/Files/Trip");
    expect(filesPlace("shared")).toBe("shared/Files");
    expect(filesPlace("shared/Photos/2026")).toBe("shared/Files");
    expect(filesPlace("spaces")).toBe("");
    expect(filesPlace(undefined)).toBe("");
  });
});

describe("files order", () => {
  it("keeps the server's folder order by name and sorts files naturally", () => {
    const names = filesItems(tree, { key: "name", desc: false }).map((i) => i.name);
    expect(names).toEqual(["2026", "2025", "b9.jpg", "b10.jpg"]);
  });
  it("sorts by size and date, folders first", () => {
    expect(filesItems(tree, { key: "size", desc: true }).map((i) => i.name)).toEqual([
      "2025",
      "2026",
      "b9.jpg",
      "b10.jpg",
    ]);
    expect(filesItems(tree, { key: "modified", desc: false }).map((i) => i.name)).toEqual([
      "2025",
      "2026",
      "b9.jpg",
      "b10.jpg",
    ]);
  });
});

describe("files selection", () => {
  const order = ["a", "b", "c", "d"];
  it("selects one, toggles and ranges", () => {
    let s = filesSelect(order, [], null, "b", "only");
    expect(s).toEqual({ selected: ["b"], anchor: "b" });
    s = filesSelect(order, s.selected, s.anchor, "d", "range");
    expect(s.selected).toEqual(["b", "c", "d"]);
    s = filesSelect(order, s.selected, s.anchor, "c", "toggle");
    expect(s.selected).toEqual(["b", "d"]);
    s = filesSelect(order, s.selected, "d", "a", "range");
    expect(s.selected).toEqual(["a", "b", "c", "d"]);
  });
});

describe("files types", () => {
  it("knows common kinds", () => {
    expect(filesType("text/plain", "notes.txt")).toBe("text");
    expect(filesType("application/octet-stream", "budget.xlsx")).toBe("spreadsheet");
    expect(filesType("application/zip", "a.zip")).toBe("archive");
    expect(filesType("application/octet-stream", "data.csv")).toBe("text");
    expect(filesType("video/quicktime", "a.mov")).toBe("video");
    expect(filesType("application/pdf", "a")).toBe("pdf");
  });
});

describe("editing", () => {
  it("knows what a file is edited with", () => {
    const kinds = Object.fromEntries(
      [
        ["text/plain", "note.md"],
        ["text/csv", "bank.csv"],
        ["application/octet-stream", "data.tsv"],
        ["video/mp2t", "app.ts"],
        ["text/plain", "page.vue"],
        ["image/svg+xml", "logo.svg"],
        ["text/plain", "README"],
        ["image/png", "photo.png"],
        ["application/zip", "a.zip"],
        ["application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "a.xlsx"],
      ].map(([mime, name]) => [name, editorKind(mime as string, name as string)]),
    );
    expect(kinds).toEqual({
      "note.md": "markdown",
      "bank.csv": "csv",
      "data.tsv": "csv",
      "app.ts": "code",
      "page.vue": "code",
      "logo.svg": "code",
      README: "code",
      "photo.png": "picture",
      "a.zip": null,
      "a.xlsx": null,
    });
  });

  it("colors code by its name", () => {
    expect(["a.tsx", "b.PHP", "c.svg", "d.txt", "e.md"].map(codeLanguage)).toEqual([
      "tsx",
      "php",
      "xml",
      null,
      "markdown",
    ]);
    expect(filesType("image/svg+xml", "logo.svg")).toBe("image");
  });
});
