import { describe, expect, it } from "vitest";
import { COLOR_NAMES, leastUsedColor } from "./colors";

describe("leastUsedColor", () => {
  it("starts with the first color, then skips those taken", () => {
    expect(leastUsedColor([])).toBe("violet");
    expect(leastUsedColor(["violet", "blue"])).toBe("teal");
  });

  it("reuses the least used once all are taken, and ignores unknown colors", () => {
    expect(leastUsedColor([...COLOR_NAMES, "violet", "beige"])).toBe("blue");
  });
});
