import { describe, expect, it } from "vitest";
import {
  cropOf,
  type ImageEdit,
  isEdited,
  mirror,
  moveCrop,
  pullCorner,
  straightenZoom,
  turnLeft,
  turnRight,
  UNTOUCHED,
  WHOLE,
} from "./image-edit";

const close = (a: object | null, b: object) => {
  for (const [k, v] of Object.entries(b))
    expect((a as Record<string, number>)[k], k).toBeCloseTo(v as number);
};

describe("picture edits", () => {
  it("come back to nothing", () => {
    let e: ImageEdit = UNTOUCHED;
    for (let i = 0; i < 4; i++) e = turnRight(e);
    expect(isEdited(e)).toBe(false);
    expect(isEdited(mirror(mirror(UNTOUCHED)))).toBe(false);
    expect(isEdited(turnLeft(turnRight(UNTOUCHED)))).toBe(false);
    expect(isEdited(turnRight(UNTOUCHED))).toBe(true);
  });

  it("turn what is seen, mirrored or not", () => {
    expect(turnRight(mirror(UNTOUCHED))).toMatchObject({ turns: 3, flip: true });
    expect(mirror({ ...UNTOUCHED, angle: 5 }).angle).toBe(-5);
  });

  it("take the crop along", () => {
    const crop = { x: 0, y: 0, width: 0.5, height: 0.2 };
    close(turnRight({ ...UNTOUCHED, crop }).crop, { x: 0.8, y: 0, width: 0.2, height: 0.5 });
    close(mirror({ ...UNTOUCHED, crop }).crop, { x: 0.5, y: 0, width: 0.5, height: 0.2 });
  });

  it("zoom only when straightened", () => {
    expect(straightenZoom(1.5, 0)).toBe(1);
    expect(straightenZoom(1, 45)).toBeCloseTo(Math.SQRT2);
  });
});

describe("the crop", () => {
  it("stays inside", () => {
    close(moveCrop({ x: 0.5, y: 0.5, width: 0.4, height: 0.4 }, 1, -1), { x: 0.6, y: 0 });
    const c = pullCorner(WHOLE, "top-left", 0.25, 0.5, null);
    close(c, { x: 0.25, y: 0.5, width: 0.75, height: 0.5 });
    close(pullCorner(c, "top-left", -9, -9, null), WHOLE);
    close(pullCorner(c, "bottom-right", -9, -9, null), { x: 0.25, width: 0.05, height: 0.05 });
  });

  it("keeps its shape", () => {
    const c = cropOf(0.5, WHOLE);
    close(c, { x: 0.25, y: 0, width: 0.5, height: 1 });
    for (const corner of ["top-left", "bottom-right"] as const) {
      const p = pullCorner(c, corner, corner === "top-left" ? 0.2 : -0.2, 0, 0.5);
      expect(p.width / p.height).toBeCloseTo(0.5);
      expect(p.width).toBeCloseTo(0.3);
    }
  });
});
