import {
  BlendMode,
  decodePDFRawStream,
  degrees,
  LineCapStyle,
  PDFArray,
  PDFCheckBox,
  PDFDict,
  PDFDocument,
  PDFDropdown,
  PDFName,
  PDFOptionList,
  type PDFPage,
  PDFRadioGroup,
  PDFRawStream,
  PDFRef,
  PDFSignature,
  PDFStream,
  PDFTextField,
  rgb,
  StandardFonts,
} from "@cantoo/pdf-lib";
import { type EditPage, HIGHLIGHT, type Mark, type PdfEdit, pointOf, turn } from "./model";

/** A PDF that only its password's owner may change. */
export class ProtectedPdf extends Error {}

export async function openPdf(bytes: Uint8Array): Promise<PDFDocument> {
  const doc = await PDFDocument.load(bytes, { ignoreEncryption: true, updateMetadata: false });
  if (doc.isEncrypted) throw new ProtectedPdf();
  return doc;
}

/** Whether someone signed it with a certificate: any change breaks that signature. */
export function isCertified(doc: PDFDocument): boolean {
  if (doc.catalog.has(PDFName.of("Perms"))) return true;
  if (!doc.catalog.has(PDFName.of("AcroForm"))) return false;
  return doc
    .getForm()
    .getFields()
    .some((f) => f instanceof PDFSignature && f.acroField.dict.has(PDFName.of("V")));
}

/** A picture as a PDF of one page, no larger than an A4. */
export async function pictureAsPdf(bytes: Uint8Array, mime: string): Promise<Uint8Array> {
  const doc = await PDFDocument.create();
  const img = mime === "image/png" ? await doc.embedPng(bytes) : await doc.embedJpg(bytes);
  const lying = img.width > img.height;
  const [w, h] = lying ? [842, 595] : [595, 842];
  const by = Math.min(w / img.width, h / img.height);
  const page = doc.addPage([img.width * by, img.height * by]);
  page.drawImage(img, { x: 0, y: 0, width: page.getWidth(), height: page.getHeight() });
  return doc.save();
}

/** Text the standard fonts of PDFs can't write (other alphabets, emoji), as a picture. */
export type TextPicture = (text: string, size: number, color: string) => Promise<Uint8Array>;

const INHERITED = ["Resources", "MediaBox", "CropBox", "Rotate"];

/**
 * Write the edit into `sources[0]`; the pages of the other sources are copied into it. What isn't
 * on a page any more leaves the file, not only the list of its pages.
 */
export async function writePdf(
  sources: Uint8Array[],
  edit: PdfEdit,
  picture: TextPicture,
): Promise<Uint8Array> {
  const doc = await openPdf(sources[0] as Uint8Array);
  fill(doc, edit.fields);
  const own = doc.getPages();
  for (const p of own) keepInherited(p);

  // The added pages, each source copied at once so that its pages share their fonts.
  const added = new Map<EditPage, PDFPage>();
  for (let s = 1; s < sources.length; s++) {
    const wanted = edit.pages.filter((p) => p.source === s);
    if (!wanted.length) continue;
    const other = await openPdf(sources[s] as Uint8Array);
    // Its fields would lose their form: what they hold becomes part of the page.
    if (other.catalog.has(PDFName.of("AcroForm"))) other.getForm().flatten();
    for (const p of other.getPages()) keepInherited(p);
    const copies = await doc.copyPages(
      other,
      wanted.map((p) => p.index),
    );
    wanted.forEach((p, i) => {
      const copy = copies[i];
      if (copy) added.set(p, doc.addPage(copy));
    });
  }

  const pages = edit.pages.map((p) => (p.source === 0 ? own[p.index] : added.get(p)) as PDFPage);
  const gone = own.filter((p) => !pages.includes(p));
  if (gone.length) forget(doc, gone, pages);

  const fonts = new Map<string, Awaited<ReturnType<PDFDocument["embedFont"]>>>();
  const font = async (name: StandardFonts) => {
    const known = fonts.get(name) ?? (await doc.embedFont(name));
    fonts.set(name, known);
    return known;
  };
  for (const [i, p] of edit.pages.entries()) {
    const page = pages[i] as PDFPage;
    for (const m of p.marks) {
      if (overField(page, m)) await stamp(doc, page, m, picture);
      else await draw(doc, page, m, font, picture);
    }
    if (p.turned) page.setRotation(degrees(turn(page.getRotation().angle, p.turned)));
  }

  // One flat list of pages, in their new order.
  const root = doc.catalog.Pages();
  const rootRef = doc.catalog.get(PDFName.of("Pages")) as PDFRef;
  const kids = doc.context.obj(pages.map((p) => p.ref));
  for (const p of pages) p.node.set(PDFName.of("Parent"), rootRef);
  root.set(PDFName.of("Kids"), kids);
  root.set(PDFName.of("Count"), doc.context.obj(pages.length));

  await doc.flush();
  sweep(doc);
  return doc.save({ addDefaultPage: false, updateFieldAppearances: false });
}

/** A page keeps what it got from the group of pages it was in. */
function keepInherited(p: PDFPage) {
  for (const k of INHERITED) {
    const name = PDFName.of(k);
    if (p.node.has(name)) continue;
    const v = p.node.getInheritableAttribute(name);
    if (v) p.node.set(name, v);
  }
}

function fill(doc: PDFDocument, values: PdfEdit["fields"]) {
  const entries = Object.entries(values);
  if (!entries.length) return;
  const form = doc.getForm();
  for (const [name, value] of entries) {
    const f = form.getFieldMaybe(name);
    if (!f || f.isReadOnly()) continue;
    if (f instanceof PDFTextField) f.setText(String(value));
    else if (f instanceof PDFCheckBox) value ? f.check() : f.uncheck();
    else if (f instanceof PDFDropdown || f instanceof PDFOptionList)
      value ? f.select(String(value)) : f.clear();
    else if (f instanceof PDFRadioGroup) {
      // The page names the state of a button; the form, the option it stands for.
      const at = f.acroField
        .getWidgets()
        .findIndex((w) => w.getOnValue()?.decodeText() === String(value));
      const option = f.getOptions()[at];
      if (option !== undefined) f.select(option);
    }
  }
  // Letters the form's font lacks: the reader draws the values itself.
  try {
    form.updateFieldAppearances();
  } catch {
    form.acroForm.dict.set(PDFName.of("NeedAppearances"), doc.context.obj(true));
  }
}

const colorOf = (hex: string) =>
  rgb(
    Number.parseInt(hex.slice(1, 3), 16) / 255,
    Number.parseInt(hex.slice(3, 5), 16) / 255,
    Number.parseInt(hex.slice(5, 7), 16) / 255,
  );

/** Where the first line of a text sits under the top of its box, and the next ones under it. */
export const BASELINE = 0.946;
export const LINE = 1.2;

async function draw(
  doc: PDFDocument,
  page: PDFPage,
  m: Mark,
  font: (name: StandardFonts) => Promise<Awaited<ReturnType<PDFDocument["embedFont"]>>>,
  picture: TextPicture,
) {
  const rotate = degrees(m.turn);
  if (m.kind === "highlight") {
    // A rectangle grows right and up from its corner at the bottom left.
    const [x, y] = pointOf(m, 0, m.height);
    page.drawRectangle({
      x,
      y,
      width: m.width,
      height: m.height,
      rotate,
      color: colorOf(HIGHLIGHT),
      blendMode: BlendMode.Multiply,
    });
    return;
  }
  if (m.kind === "drawing") {
    for (const s of m.strokes) {
      const points: string[] = [];
      for (let i = 0; i + 1 < s.length; i += 2) {
        const [x, y] = pointOf(m, (s[i] as number) * m.width, (s[i + 1] as number) * m.height);
        // Paths go down the page where the file's own points go up.
        points.push(`${x.toFixed(2)} ${(-y).toFixed(2)}`);
      }
      // A dot is a line to itself, which its round ends make visible.
      if (points.length === 1) points.push(points[0] as string);
      page.drawSvgPath(`M ${points.join(" L ")}`, {
        x: 0,
        y: 0,
        borderColor: colorOf(m.color),
        borderWidth: m.line,
        borderLineCap: LineCapStyle.Round,
      });
    }
    return;
  }
  if (!m.text.trim()) return;
  const f = await font(m.script ? StandardFonts.TimesRomanItalic : StandardFonts.Helvetica);
  const lines = m.text.split("\n");
  // The font would write a "?" for a letter it lacks.
  const known = new Set(f.getCharacterSet());
  const writable = lines.every((l) => [...l].every((c) => known.has(c.codePointAt(0) ?? 0)));
  if (!writable) {
    const img = await doc.embedPng(await picture(m.text, m.size, m.color));
    // Drawn four times larger, to stay sharp.
    const [width, height] = [img.width / 4, img.height / 4];
    const [x, y] = pointOf(m, 0, height);
    page.drawImage(img, { x, y, width, height, rotate });
    return;
  }
  for (const [i, l] of lines.entries()) {
    const [x, y] = pointOf(m, 0, (BASELINE + i * LINE) * m.size);
    page.drawText(l, { x, y, size: m.size, font: f, color: colorOf(m.color), rotate });
  }
}

/** The corners of what a mark covers on its page: left, bottom, right, top. */
function coverOf(m: Mark): [number, number, number, number] {
  const room = m.kind === "drawing" ? m.line : 1;
  const a = pointOf(m, -room, -room);
  const b = pointOf(m, m.width + room, m.height + room);
  return [Math.min(a[0], b[0]), Math.min(a[1], b[1]), Math.max(a[0], b[0]), Math.max(a[1], b[1])];
}

/** Whether it touches a field, whose box would hide what is under it. */
function overField(page: PDFPage, m: Mark): boolean {
  const annots = page.node.Annots();
  const [left, bottom, right, top] = coverOf(m);
  for (let i = 0; annots && i < annots.size(); i++) {
    const a = annots.lookupMaybe(i, PDFDict);
    if (a?.get(PDFName.of("Subtype")) !== PDFName.of("Widget")) continue;
    const r = a.lookupMaybe(PDFName.of("Rect"), PDFArray)?.asRectangle();
    if (r && r.x < right && r.x + r.width > left && r.y < top && r.y + r.height > bottom)
      return true;
  }
  return false;
}

/** Put a mark above the fields of the page: a stamp, printed with it and locked in its place. */
async function stamp(doc: PDFDocument, page: PDFPage, m: Mark, picture: TextPicture) {
  const [left, bottom, right, top] = coverOf(m);
  const sheet = await PDFDocument.create();
  const drawn = sheet.addPage([1, 1]);
  await draw(sheet, drawn, m, (name) => sheet.embedFont(name), picture);
  await sheet.flush();
  const look = await doc.embedPage(drawn, { left, bottom, right, top });
  const { context } = doc;
  const [print, locked] = [4, 128];
  const annot = context.register(
    context.obj({
      Type: "Annot",
      Subtype: "Stamp",
      Rect: [left, bottom, right, top],
      F: print + locked,
      AP: { N: look.ref },
      P: page.ref,
    }),
  );
  page.node.addAnnot(annot);
}

/** Empty the pages that leave: links to them may stay, nothing they held does. */
function forget(doc: PDFDocument, gone: PDFPage[], kept: PDFPage[]) {
  const { context, catalog } = doc;
  const refs = new Set(gone.map((p) => p.ref.toString()));

  // The fields that were on them, with what they hold.
  if (catalog.has(PDFName.of("AcroForm"))) {
    const widgets = new Set<string>();
    for (const p of gone) {
      const annots = p.node.Annots();
      for (let i = 0; annots && i < annots.size(); i++) widgets.add(String(annots.get(i)));
    }
    const pageOf = new Set(kept.flatMap((p) => p.node.Annots()?.asArray().map(String) ?? []));
    const prune = (list: PDFArray) => {
      for (let i = list.size() - 1; i >= 0; i--) {
        const dict = list.lookupMaybe(i, PDFDict);
        const kids = dict?.lookupMaybe(PDFName.of("Kids"), PDFArray);
        if (kids) prune(kids);
        const id = String(list.get(i));
        const left = kids ? kids.size() > 0 : !widgets.has(id) || pageOf.has(id);
        if (!left) list.remove(i);
      }
    };
    const fields = doc.getForm().acroForm.dict.lookupMaybe(PDFName.of("Fields"), PDFArray);
    if (fields) prune(fields);
  }

  // Pictures of a set shared by all pages, that only the pages that leave showed.
  const lost = new Set<string>();
  for (const p of gone) for (const [, v] of picturesOf(p)?.entries() ?? []) lost.add(String(v));
  for (const p of kept) {
    const all = picturesOf(p);
    if (!all?.entries().some(([, v]) => lost.has(String(v)))) continue;
    const used = shown(p);
    if (!used) continue;
    const mine = all.clone(context);
    for (const [name] of all.entries()) if (!used.has(name.asString())) mine.delete(name);
    const resources = (p.node.Resources() as PDFDict).clone(context);
    resources.set(PDFName.of("XObject"), mine);
    p.node.set(PDFName.of("Resources"), resources);
  }

  for (const p of gone)
    for (const [name] of p.node.entries()) if (name !== PDFName.of("Type")) p.node.delete(name);

  // The text for screen readers and the chapters repeat what pages say.
  catalog.delete(PDFName.of("StructTreeRoot"));
  catalog.delete(PDFName.of("MarkInfo"));
  catalog.delete(PDFName.of("Threads"));
  catalog.delete(PDFName.of("PageLabels"));
  const outlines = catalog.lookupMaybe(PDFName.of("Outlines"), PDFDict);
  if (outlines && leadsTo(outlines, refs)) catalog.delete(PDFName.of("Outlines"));
}

const picturesOf = (p: PDFPage) => p.node.Resources()?.lookupMaybe(PDFName.of("XObject"), PDFDict);

/** The names of the pictures a page shows; `null` when it can't be known for sure. */
function shown(p: PDFPage): Set<string> | null {
  const contents = p.node.Contents();
  const streams =
    contents instanceof PDFArray
      ? contents.asArray().map((_, i) => contents.lookup(i))
      : [contents];
  const names = new Set<string>();
  let text = "";
  try {
    for (const s of streams) {
      if (!(s instanceof PDFRawStream)) return null;
      text += `${new TextDecoder("latin1").decode(decodePDFRawStream(s).decode())}\n`;
    }
  } catch {
    return null;
  }
  for (const m of text.matchAll(/(\/[^\s/<>[\](){}%]+)\s+Do\b/g)) names.add(m[1] as string);
  // A drawing without resources of its own takes those of its page: its names aren't in the page.
  const all = picturesOf(p);
  for (const [name, ref] of all?.entries() ?? []) {
    const x = p.doc.context.lookup(ref);
    if (
      names.has(name.asString()) &&
      x instanceof PDFStream &&
      x.dict.get(PDFName.of("Subtype")) === PDFName.of("Form") &&
      !x.dict.has(PDFName.of("Resources"))
    )
      return null;
  }
  return names;
}

/** Whether a chapter leads to one of these pages, or somewhere only its name says. */
function leadsTo(outlines: PDFDict, refs: Set<string>): boolean {
  const seen = new Set<PDFDict>();
  const next = [outlines.lookupMaybe(PDFName.of("First"), PDFDict)];
  while (next.length) {
    const item = next.pop();
    if (!item || seen.has(item)) continue;
    seen.add(item);
    const action = item.lookup(PDFName.of("A"));
    const dest =
      item.lookup(PDFName.of("Dest")) ??
      (action instanceof PDFDict ? action.lookup(PDFName.of("D")) : undefined);
    if (dest instanceof PDFArray ? refs.has(String(dest.get(0))) : !!dest) return true;
    next.push(item.lookupMaybe(PDFName.of("First"), PDFDict));
    next.push(item.lookupMaybe(PDFName.of("Next"), PDFDict));
  }
  return false;
}

/** Take out of the file every object nothing leads to any more. */
function sweep(doc: PDFDocument) {
  const { context } = doc;
  const seen = new Set<string>();
  const next: unknown[] = [
    context.trailerInfo.Root,
    context.trailerInfo.Info,
    context.trailerInfo.ID,
  ];
  while (next.length) {
    const o = next.pop();
    if (o instanceof PDFRef) {
      const id = o.toString();
      if (seen.has(id)) continue;
      seen.add(id);
      next.push(context.lookup(o));
    } else if (o instanceof PDFArray) next.push(...o.asArray());
    else if (o instanceof PDFDict) next.push(...o.values());
    else if (o instanceof PDFStream) next.push(...o.dict.values());
  }
  for (const [ref] of context.enumerateIndirectObjects())
    if (!seen.has(ref.toString())) context.delete(ref);
}
