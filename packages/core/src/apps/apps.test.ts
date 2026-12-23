import { describe, expect, it } from "vitest";
import { APP_IDS, toggleApp } from "./index";

describe("toggleApp", () => {
  it("turns one app on or off", () => {
    expect(toggleApp(APP_IDS, "money", false)).toEqual(APP_IDS.filter((a) => a !== "money"));
    expect(toggleApp(["shopping"], "money", true)).toEqual(["money", "shopping"]);
  });

  it("keeps navigation order", () => {
    expect(toggleApp(["shopping"], "documents", true)).toEqual(["documents", "shopping"]);
  });
});
