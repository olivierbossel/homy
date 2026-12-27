import { describe, expect, it } from "vitest";
import { orderSpaces, selectionOf } from "./spaces";

const family = { id: "family", kind: "family", owner_user_id: null };
const mine = { id: "mine", kind: "personal", owner_user_id: "me" };
const parents = { id: "parents", kind: "shared", owner_user_id: null };
const child = { id: "child", kind: "personal", owner_user_id: "kid" };
const spaces = [child, family, parents, mine];

describe("orderSpaces", () => {
  it("puts Mine first, then Family, shared spaces and children's", () => {
    expect(orderSpaces(spaces, "me").map((s) => s.id)).toEqual([
      "mine",
      "family",
      "parents",
      "child",
    ]);
  });
});

describe("selectionOf", () => {
  const ids = (saved: string[] | undefined) =>
    selectionOf(orderSpaces(spaces, "me"), saved, "me").map((s) => s.id);

  it("is Mine and Family until the member chooses", () => {
    expect(ids(undefined)).toEqual(["mine", "family"]);
  });

  it("is what they chose, in the order of the selector", () => {
    expect(ids(["parents", "mine"])).toEqual(["mine", "parents"]);
    expect(ids(["child"])).toEqual(["child"]);
  });

  it("drops spaces they no longer see, and is never empty", () => {
    expect(ids(["left", "parents"])).toEqual(["parents"]);
    expect(ids(["left"])).toEqual(["mine", "family"]);
    expect(ids([])).toEqual(["mine", "family"]);
  });
});
