/** A CSV file as a table, with what is needed to write it back the way it was. */
export interface CsvTable {
  rows: string[][];
  separator: string;
  /** Every field was quoted, as some banks export them. */
  quoted: boolean;
  /** The file ended with a line break. */
  finalBreak: boolean;
}

const SEPARATORS = [",", ";", "\t", "|"];

/** The separator found most evenly on the first lines, outside of quotes. */
export function csvSeparator(text: string, name = ""): string {
  if (/\.tsv$/i.test(name)) return "\t";
  let best = ",";
  let most = 0;
  for (const s of SEPARATORS) {
    const widths = readCsv(text.slice(0, 20_000), s)
      .rows.slice(0, 10)
      .map((r) => r.length);
    const first = widths[0] ?? 1;
    if (first < 2) continue;
    const score = widths.filter((w) => w === first).length * 100 + first;
    if (score > most) {
      most = score;
      best = s;
    }
  }
  return best;
}

/** Read `text` (lines end with `\n`), keeping every field as it is written. */
export function readCsv(text: string, separator: string): CsvTable {
  const rows: string[][] = [];
  let row: string[] = [];
  let field = "";
  let inside = false;
  let wasQuoted = false;
  let quotes = 0;
  let filled = 0;
  const endField = () => {
    if (wasQuoted) quotes++;
    if (wasQuoted || field !== "") filled++;
    row.push(field);
    field = "";
    wasQuoted = false;
  };
  for (let i = 0; i < text.length; i++) {
    const c = text[i] as string;
    if (inside) {
      if (c !== '"') field += c;
      else if (text[i + 1] === '"') {
        field += '"';
        i++;
      } else inside = false;
    } else if (c === '"' && field === "" && !wasQuoted) {
      inside = true;
      wasQuoted = true;
    } else if (c === separator) endField();
    else if (c === "\n") {
      endField();
      rows.push(row);
      row = [];
    } else field += c;
  }
  const finalBreak = text.endsWith("\n") && !inside;
  if (!finalBreak && (text !== "" || row.length)) {
    endField();
    rows.push(row);
  }
  return { rows, separator, quoted: filled > 0 && quotes === filled, finalBreak };
}

/** The table as text, lines ending with `\n`. */
export function writeCsv(t: CsvTable): string {
  const field = (v: string) =>
    (t.quoted && v !== "") || v.includes(t.separator) || v.includes("\n") || v.startsWith('"')
      ? `"${v.replaceAll('"', '""')}"`
      : v;
  const lines = t.rows.map((r) =>
    // A row with one empty field would read back as a blank line, which is the same.
    r.map(field).join(t.separator),
  );
  return lines.join("\n") + (t.finalBreak && lines.length ? "\n" : "");
}

/** `0` → `A`, `26` → `AA`: how a spreadsheet names its columns. */
export function columnName(i: number): string {
  let n = i + 1;
  let out = "";
  while (n > 0) {
    out = String.fromCharCode(65 + ((n - 1) % 26)) + out;
    n = Math.floor((n - 1) / 26);
  }
  return out;
}
