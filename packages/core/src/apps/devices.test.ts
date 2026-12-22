import { describe, expect, it } from "vitest";
import { deviceState } from "./devices";

describe("deviceState", () => {
  it("puts failures first, then waiting items", () => {
    expect(deviceState({ failed: 2, pending: 5, last_sync: "2026-12-22T10:00:00Z" })).toBe(
      "failed",
    );
    expect(deviceState({ failed: 0, pending: 5, last_sync: null })).toBe("waiting");
  });
  it("tells a phone that never finished a backup from one that is up to date", () => {
    expect(deviceState({ failed: 0, pending: 0, last_sync: null })).toBe("never");
    expect(deviceState({ failed: 0, pending: 0, last_sync: "2026-12-22T10:00:00Z" })).toBe(
      "upToDate",
    );
  });
});
