// Text-only PDFs (one page, Helvetica), enough for invoices, contracts and letters whose text
// Homy reads like a real scan's.

/** WinAnsi bytes for the characters outside Latin-1 that French text uses. */
const WIN_ANSI: Record<string, number> = {
  "€": 0x80,
  "…": 0x85,
  "‘": 0x91,
  "’": 0x92,
  "“": 0x93,
  "”": 0x94,
  "–": 0x96,
  "—": 0x97,
  œ: 0x9c,
  Œ: 0x8c,
};

/**
 * A PDF string in WinAnsi, `(`, `)` and `\` escaped. Returned as a "binary" JS string whose
 * char codes are the bytes, written with `latin1`.
 */
const pdfText = (s: string) =>
  [...s.replace(/[\\()]/g, (c) => `\\${c}`)]
    .map((c) => {
      const code = c.codePointAt(0) ?? 63;
      return String.fromCharCode(WIN_ANSI[c] ?? (code < 256 ? code : 63));
    })
    .join("");

export interface PdfLine {
  text: string;
  /** Font size; 10 by default. */
  size?: number;
  bold?: boolean;
  /** Blank lines before this one. */
  gap?: number;
}

/** A one-page A4 PDF, one entry per line (strings are plain 10 pt lines). */
export function pdf(lines: (string | PdfLine)[]): Buffer {
  let y = 800;
  const ops: string[] = [];
  for (const l of lines) {
    const line = typeof l === "string" ? { text: l } : l;
    const size = line.size ?? 10;
    y -= (line.gap ?? 0) * 14 + size + 4;
    ops.push(`BT /${line.bold ? "F2" : "F1"} ${size} Tf 56 ${y} Td (${pdfText(line.text)}) Tj ET`);
  }
  const content = ops.join("\n");
  const objects = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>",
    `<< /Length ${Buffer.byteLength(content, "latin1")} >>\nstream\n${content}\nendstream`,
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>",
  ];
  let out = "%PDF-1.4\n";
  const offsets: number[] = [];
  objects.forEach((o, i) => {
    offsets.push(Buffer.byteLength(out, "latin1"));
    out += `${i + 1} 0 obj\n${o}\nendobj\n`;
  });
  const xref = Buffer.byteLength(out, "latin1");
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const off of offsets) out += `${String(off).padStart(10, "0")} 00000 n \n`;
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return Buffer.from(out, "latin1");
}

/** CHF 1'234.50, as Swiss invoices print amounts. */
export function chf(minor: number): string {
  const s = (Math.abs(minor) / 100).toFixed(2);
  const [int, dec] = s.split(".");
  return `CHF ${(minor < 0 ? "-" : "") + (int ?? "").replace(/\B(?=(\d{3})+(?!\d))/g, "'")}.${dec}`;
}
