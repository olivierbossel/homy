import { describe, expect, it } from "vitest";
import { wav } from "./recorder";

describe("wav", () => {
  it("writes 16-bit mono at 16 kHz", async () => {
    const file = wav(new Float32Array([0, 0.5, -1, 2]));
    const v = new DataView(await file.arrayBuffer());
    const text = (at: number) =>
      String.fromCharCode(...[0, 1, 2, 3].map((i) => v.getUint8(at + i)));
    expect([text(0), text(8), text(12), text(36)]).toEqual(["RIFF", "WAVE", "fmt ", "data"]);
    expect(v.getUint32(24, true)).toBe(16_000);
    expect(v.getUint32(40, true)).toBe(8);
    expect([0, 1, 2, 3].map((i) => v.getInt16(44 + i * 2, true))).toEqual([
      0, 16383, -32767, 32767,
    ]);
  });
});
