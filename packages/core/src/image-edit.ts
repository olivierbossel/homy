import type { Schemas } from "@homy/api-client";

/** What to do to a picture; the server does it to the full-size file (`image_edit.rs`). */
export type ImageEdit = Required<Omit<Schemas["ImageEdit"], "crop">> & { crop: Crop | null };
export type Crop = Schemas["Crop"];
export type Corner = "top-left" | "top-right" | "bottom-left" | "bottom-right";

export const WHOLE: Crop = { x: 0, y: 0, width: 1, height: 1 };
export const UNTOUCHED: ImageEdit = {
  turns: 0,
  flip: false,
  angle: 0,
  crop: null,
  brightness: 0,
  contrast: 0,
  saturation: 0,
};
/** The smallest crop, as a part of the picture's width and height. */
const MIN = 0.05;

export const isEdited = (e: ImageEdit) => JSON.stringify(e) !== JSON.stringify(UNTOUCHED);

const clamp = (v: number, min: number, max: number) => Math.min(max, Math.max(min, v));
const turnedCrop = (c: Crop | null): Crop | null =>
  c && { x: 1 - c.y - c.height, y: c.x, width: c.height, height: c.width };

/** Turn the picture as it is seen a quarter to the right, with its crop. */
export function turnRight(e: ImageEdit): ImageEdit {
  // The turn comes before the mirror, where it goes the other way.
  return { ...e, turns: (e.turns + (e.flip ? 3 : 1)) % 4, crop: turnedCrop(e.crop) };
}
export const turnLeft = (e: ImageEdit) => turnRight(turnRight(turnRight(e)));

/** Mirror the picture as it is seen, left to right, with its crop. */
export const mirror = (e: ImageEdit): ImageEdit => ({
  ...e,
  flip: !e.flip,
  // `-0` would count as a change.
  angle: e.angle ? -e.angle : 0,
  crop: e.crop && { ...e.crop, x: 1 - e.crop.x - e.crop.width },
});

/** Its shape (width / height) once turned, before the crop. */
export const turnedRatio = (width: number, height: number, turns: number) =>
  turns % 2 ? height / width : width / height;

/** How much a picture is enlarged so that straightening it leaves no empty corner. */
export function straightenZoom(ratio: number, angle: number): number {
  const a = (Math.abs(angle) * Math.PI) / 180;
  return Math.cos(a) + Math.sin(a) * Math.max(ratio, 1 / ratio);
}

export const moveCrop = (c: Crop, dx: number, dy: number): Crop => ({
  ...c,
  x: clamp(c.x + dx, 0, 1 - c.width),
  y: clamp(c.y + dy, 0, 1 - c.height),
});

/**
 * Pull a corner of the crop; the opposite one stays. `shape` keeps its proportions: its width over
 * its height, both as parts of the picture.
 */
export function pullCorner(
  c: Crop,
  corner: Corner,
  dx: number,
  dy: number,
  shape: number | null,
): Crop {
  const left = corner.endsWith("left");
  const top = corner.startsWith("top");
  const right = c.x + c.width;
  const bottom = c.y + c.height;
  const roomX = left ? right : 1 - c.x;
  const roomY = top ? bottom : 1 - c.y;
  let width = clamp(c.width + (left ? -dx : dx), Math.min(MIN, roomX), roomX);
  let height = clamp(c.height + (top ? -dy : dy), Math.min(MIN, roomY), roomY);
  if (shape) {
    // Follow the direction that was pulled most.
    if (Math.abs(dy) * shape > Math.abs(dx)) width = height * shape;
    width = Math.min(width, roomX, roomY * shape);
    height = width / shape;
  }
  return { x: left ? right - width : c.x, y: top ? bottom - height : c.y, width, height };
}

/** The largest crop of a shape (width over height, as parts of the picture), around the middle of
 * the one there was. */
export function cropOf(shape: number, from: Crop): Crop {
  const width = Math.min(1, shape);
  const height = width / shape;
  return moveCrop(
    {
      x: from.x + from.width / 2 - width / 2,
      y: from.y + from.height / 2 - height / 2,
      width,
      height,
    },
    0,
    0,
  );
}

/** The light of an edit as a CSS filter, which the server computes the same way. */
export const cssFilter = (e: ImageEdit) =>
  `brightness(${1 + e.brightness / 200}) contrast(${1 + e.contrast / 200}) saturate(${1 + e.saturation / 100})`;
