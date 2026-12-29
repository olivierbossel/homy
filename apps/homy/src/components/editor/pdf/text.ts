import { BASELINE, LINE } from "./model";

const fontOf = (size: number, script?: boolean) =>
  script
    ? `italic ${size}px "Times New Roman", Times, serif`
    : `${size}px Helvetica, Arial, sans-serif`;

let measuring: CanvasRenderingContext2D | null = null;

/** The room a text takes, in the unit of its size. */
export function textSize(text: string, size: number, script?: boolean) {
  measuring ??= document.createElement("canvas").getContext("2d");
  const lines = text.split("\n");
  let width = 0;
  if (measuring) {
    // Measured large: small sizes are rounded.
    measuring.font = fontOf(100, script);
    width = Math.max(...lines.map((l) => measuring?.measureText(l).width ?? 0));
  }
  return { width: Math.max((width * size) / 100, size / 2), height: lines.length * LINE * size };
}

/** A text as a picture four times its size, for letters the fonts of PDFs lack. */
export async function textPicture(text: string, size: number, color: string) {
  const { width, height } = textSize(text, size * 4);
  const canvas = document.createElement("canvas");
  canvas.width = Math.ceil(width);
  canvas.height = Math.ceil(height);
  const g = canvas.getContext("2d");
  if (!g) throw new Error("no canvas");
  g.font = fontOf(size * 4);
  g.fillStyle = color;
  for (const [i, l] of text.split("\n").entries())
    g.fillText(l, 0, (BASELINE + i * LINE) * size * 4);
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/png"));
  if (!blob) throw new Error("no picture");
  return new Uint8Array(await blob.arrayBuffer());
}
