/** Text as it is edited (lines end with `\n`), and how the file wrote it. */
export interface TextFile {
  text: string;
  /** It starts with a byte order mark, as Excel likes it. */
  bom: boolean;
  /** Its lines end with `\r\n`, as on Windows. */
  crlf: boolean;
}

/** Larger files are only downloaded. */
export const EDIT_MAX = 1024 * 1024;

/** Read a text file; `null` when it isn't UTF-8 text, and saving it would damage it. */
export function decodeText(bytes: ArrayBuffer): TextFile | null {
  let raw: string;
  try {
    raw = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);
  } catch {
    return null;
  }
  if (raw.includes("\0")) return null;
  const bom = raw.startsWith("\uFEFF");
  if (bom) raw = raw.slice(1);
  const crlf = raw.includes("\r\n");
  return { text: raw.replace(/\r\n?/g, "\n"), bom, crlf };
}

/** The file to save, written the way it was. */
export function encodeText(f: TextFile, mime: string): Blob {
  const text = f.crlf ? f.text.replaceAll("\n", "\r\n") : f.text;
  return new Blob([f.bom ? "\uFEFF" : "", text], { type: mime });
}
