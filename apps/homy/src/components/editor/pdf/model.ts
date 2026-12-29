/** What the PDF editor changes, before it is written into the file. No DOM here. */

/** The page is turned by quarters, clockwise, when it is shown. */
export type Turn = 0 | 90 | 180 | 270;

export const COLORS = ["#111827", "#1d4ed8", "#b91c1c"] as const;
export const HIGHLIGHT = "#fde047";

interface Placed {
  id: string;
  /**
   * Where its top left corner is, in the page's own points (from the bottom left), and its size.
   * A page can turn or be cropped without moving what is on it.
   */
  x: number;
  y: number;
  width: number;
  height: number;
  /** How the page was turned when it was put there: it stays straight for who put it. */
  turn: Turn;
}

/** Lines: a signature, a tick, a cross, something drawn. Points are parts of its box, 0 to 1. */
export interface DrawingMark extends Placed {
  kind: "drawing";
  what: "signature" | "check" | "cross" | "drawing";
  color: string;
  /** In points. */
  line: number;
  strokes: number[][];
}

export interface HighlightMark extends Placed {
  kind: "highlight";
}

export interface TextMark extends Placed {
  kind: "text";
  text: string;
  size: number;
  color: string;
  /** A name typed as a signature. */
  script?: boolean;
}

export type Mark = DrawingMark | HighlightMark | TextMark;

/** A page of the result: the page `index` of one of the files put together. */
export interface EditPage {
  id: string;
  source: number;
  index: number;
  /** Turned further than in its file. */
  turned: Turn;
  marks: Mark[];
}

/** What a form field holds: its text, its choice, or whether it is ticked. */
export type FieldValue = string | boolean;

export interface PdfEdit {
  pages: EditPage[];
  fields: Record<string, FieldValue>;
}

export const turn = (a: number, by: number) => ((((a + by) % 360) + 360) % 360) as Turn;

/** The page's own directions of "right" and "down" for who sees it turned by `t`. */
export function axes(t: Turn) {
  switch (t) {
    case 90:
      return { right: [0, 1], down: [1, 0] } as const;
    case 180:
      return { right: [-1, 0], down: [0, 1] } as const;
    case 270:
      return { right: [0, -1], down: [-1, 0] } as const;
    default:
      return { right: [1, 0], down: [0, -1] } as const;
  }
}

/** A point of a mark (from its top left corner, in points) on its page. */
export function pointOf(m: Placed, dx: number, dy: number): [number, number] {
  const { right, down } = axes(m.turn);
  return [m.x + right[0] * dx + down[0] * dy, m.y + right[1] * dx + down[1] * dy];
}

/** Lines of the space around a tick and a cross, in their box. */
export const CHECK = [[0.08, 0.55, 0.38, 0.86, 0.94, 0.14]];
export const CROSS = [
  [0.12, 0.12, 0.88, 0.88],
  [0.88, 0.12, 0.12, 0.88],
];

/** Move a page before the page `to` (its place now); `to` past the end puts it last. */
export function movePage(pages: EditPage[], from: number, to: number): EditPage[] {
  const page = pages[from];
  if (!page || to === from || to === from + 1) return pages;
  const rest = pages.filter((_, i) => i !== from);
  rest.splice(to > from ? to - 1 : to, 0, page);
  return rest;
}

export const turnPages = (pages: EditPage[], ids: Set<string>, by: number) =>
  pages.map((p) => (ids.has(p.id) ? { ...p, turned: turn(p.turned, by) } : p));

/** Strokes (points of a pad of this size) in the box that holds them, and that box. */
export function boxed(strokes: number[][]) {
  const xs = strokes.flatMap((s) => s.filter((_, i) => i % 2 === 0));
  const ys = strokes.flatMap((s) => s.filter((_, i) => i % 2 === 1));
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  const width = Math.max(Math.max(...xs) - x, 1);
  const height = Math.max(Math.max(...ys) - y, 1);
  return {
    x,
    y,
    width,
    height,
    strokes: strokes.map((s) => s.map((v, i) => (i % 2 ? (v - y) / height : (v - x) / width))),
  };
}

/** Where the first line of a text sits under the top of its box, and the next ones under it. */
export const BASELINE = 0.946;
export const LINE = 1.2;
