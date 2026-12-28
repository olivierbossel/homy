import {
  decodePDFRawStream,
  degrees,
  PDFArray,
  PDFDict,
  PDFDocument,
  PDFName,
  PDFRawStream,
  StandardFonts,
} from "@cantoo/pdf-lib";
import { describe, expect, it } from "vitest";
import { CHECK, type EditPage, type Mark, movePage, type PdfEdit, pointOf } from "./model";
import { isCertified, openPdf, pictureAsPdf, writePdf } from "./write";

const noPicture = () => Promise.reject(new Error("no picture needed"));
const hex = (s: string) => Buffer.from(s, "latin1").toString("hex").toUpperCase();
const page = (index: number, more: Partial<EditPage> = {}): EditPage => ({
  id: `${more.source ?? 0}-${index}`,
  source: 0,
  index,
  turned: 0,
  marks: [],
  ...more,
});
const edit = (pages: EditPage[], fields: PdfEdit["fields"] = {}): PdfEdit => ({ pages, fields });

/** Pages of growing width (200, 210…), each saying its word. */
async function pdf(words: string[], more?: (d: PDFDocument) => Promise<void> | void) {
  const d = await PDFDocument.create();
  const f = await d.embedFont(StandardFonts.Helvetica);
  words.forEach((w, i) => {
    d.addPage([200 + i * 10, 300]).drawText(w, { x: 20, y: 250, size: 12, font: f });
  });
  await more?.(d);
  return d.save({ useObjectStreams: false });
}

/** Everything the file holds, its streams unpacked. */
async function all(bytes: Uint8Array) {
  const d = await PDFDocument.load(bytes);
  return d.context
    .enumerateIndirectObjects()
    .map(([, o]) =>
      o instanceof PDFRawStream
        ? `${o.dict} ${new TextDecoder("latin1").decode(decodePDFRawStream(o).decode())}`
        : String(o),
    )
    .join("\n");
}
const widths = async (bytes: Uint8Array) =>
  (await PDFDocument.load(bytes)).getPages().map((p) => p.getWidth());

describe("pages", () => {
  it("moves a page before another", () => {
    const pages = [0, 1, 2, 3].map((i) => page(i));
    const order = (from: number, to: number) => movePage(pages, from, to).map((p) => p.index);
    expect(order(0, 2)).toEqual([1, 0, 2, 3]);
    expect(order(3, 0)).toEqual([3, 0, 1, 2]);
    expect(order(1, 4)).toEqual([0, 2, 3, 1]);
    expect(order(1, 2)).toEqual([0, 1, 2, 3]);
  });

  it("are written in their new order, turned", async () => {
    const out = await writePdf(
      [await pdf(["one", "two", "three"])],
      edit([page(2, { turned: 90 }), page(0), page(1)]),
      noPicture,
    );
    expect(await widths(out)).toEqual([220, 200, 210]);
    const d = await PDFDocument.load(out);
    expect(d.getPages().map((p) => p.getRotation().angle)).toEqual([90, 0, 0]);
  });

  it("keep what they got from their group", async () => {
    const src = await pdf(["one", "two"], (d) => {
      // As many programs write it: the size and the turn are on the group.
      const root = d.catalog.Pages();
      const [a, b] = d.getPages();
      root.set(PDFName.of("MediaBox"), d.context.obj([0, 0, 500, 700]));
      root.set(PDFName.of("Rotate"), d.context.obj(90));
      a?.node.delete(PDFName.of("MediaBox"));
      b?.node.delete(PDFName.of("MediaBox"));
    });
    const out = await PDFDocument.load(await writePdf([src], edit([page(1), page(0)]), noPicture));
    expect(out.getPages().map((p) => [p.getWidth(), p.getRotation().angle])).toEqual([
      [500, 90],
      [500, 90],
    ]);
  });

  it("leave the file when they are deleted, with all they held", async () => {
    const src = await pdf(["public", "secret"], async (d) => {
      const [a, b] = d.getPages();
      if (!a || !b) throw new Error();
      // A field, a link to the page, and a picture in a set that both pages share.
      const form = d.getForm();
      const field = form.createTextField("salary");
      field.setText("sensitive");
      field.addToPage(b);
      const kept = form.createTextField("name");
      kept.setText("Nora");
      kept.addToPage(a);
      const inner = await PDFDocument.create();
      inner.addPage([50, 50]).drawText("hidden", { x: 1, y: 1, size: 10 });
      const [x] = await d.embedPdf(await inner.save());
      if (!x) throw new Error();
      b.drawPage(x);
      a.node.set(PDFName.of("Resources"), b.node.Resources() as never);
      d.catalog.set(PDFName.of("StructTreeRoot"), d.context.obj({ Alt: "sensitive" }));
      d.catalog.set(PDFName.of("OpenAction"), d.context.obj([b.ref, "Fit"]));
    });
    const before = await all(src);
    for (const w of ["secret", "hidden"]) expect(before).toContain(hex(w));
    const out = await writePdf([src], edit([page(0)]), noPicture);
    const after = await all(out);
    expect(await widths(out)).toEqual([200]);
    expect(after).toContain(hex("public"));
    for (const w of ["secret", "hidden"]) expect(after).not.toContain(hex(w));
    for (const w of ["sensitive", "salary"]) {
      expect(after).not.toContain(w);
      expect(after).not.toContain(hex(w));
    }
    const names = (await PDFDocument.load(out)).getForm().getFields();
    expect(names.map((f) => f.getName())).toEqual(["name"]);
  });

  it("come from another file, or a picture", async () => {
    const png = Buffer.from(
      "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
      "base64",
    );
    const out = await writePdf(
      [
        await pdf(["one"]),
        await pdf(["x", "y", "z"]),
        await pictureAsPdf(new Uint8Array(png), "image/png"),
      ],
      edit([page(2, { source: 1 }), page(0), page(0, { source: 2 })]),
      noPicture,
    );
    expect(await widths(out)).toEqual([220, 200, 595]);
    const text = await all(out);
    expect(text).toContain(hex("z"));
    expect(text).not.toContain(hex("xyz"));
  });
});

describe("marks", () => {
  const box = { id: "m", x: 50, y: 200, width: 40, height: 20, turn: 0 } as const;

  it("stay straight for who put them on a turned page", () => {
    expect(pointOf({ ...box, kind: "highlight" } as Mark, 40, 20)).toEqual([90, 180]);
    // Turned clockwise: the top of the page is on its right side.
    expect(pointOf({ ...box, turn: 90, kind: "highlight" } as Mark, 40, 20)).toEqual([70, 240]);
  });

  it("are drawn into the page", async () => {
    const marks: Mark[] = [
      { ...box, kind: "text", text: "Lu et approuvé", size: 12, color: "#111827" },
      {
        ...box,
        kind: "drawing",
        what: "check",
        color: "#b91c1c",
        line: 2,
        strokes: CHECK,
      },
      { ...box, kind: "highlight" },
    ];
    const text = await all(
      await writePdf([await pdf(["one"])], edit([page(0, { marks })]), noPicture),
    );
    expect(text).toContain(hex("Lu et approuvé"));
    expect(text).toMatch(/53\.2\d* -?189/);
    expect(text).toContain("Multiply");
  });

  it("stay above the fields they touch", async () => {
    const src = await pdf(["form"], (d) => {
      const [a] = d.getPages();
      if (a)
        d.getForm().createTextField("name").addToPage(a, { x: 50, y: 180, width: 90, height: 20 });
    });
    const sign: Mark = {
      ...box,
      kind: "drawing",
      what: "signature",
      color: "#111827",
      line: 2,
      strokes: CHECK,
    };
    const away: Mark = { ...sign, id: "n", x: 10, y: 80 };
    const out = await PDFDocument.load(
      await writePdf([src], edit([page(0, { marks: [sign, away] })]), noPicture),
    );
    const annots = out.getPage(0).node.Annots();
    const kinds = annots
      ?.asArray()
      .map((_, i) => String(annots.lookup(i, PDFDict).get(PDFName.of("Subtype"))));
    // One stamp, after the field: later ones are drawn above.
    expect(kinds).toEqual(["/Widget", "/Stamp"]);
    expect(annots?.lookup(1, PDFDict).lookup(PDFName.of("Rect"), PDFArray).asRectangle()).toEqual({
      x: 48,
      y: 178,
      width: 44,
      height: 24,
    });
  });

  it("write other alphabets as a picture", async () => {
    let asked = "";
    const png = Buffer.from(
      "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
      "base64",
    );
    const m: Mark = { ...box, kind: "text", text: "Привет", size: 12, color: "#111827" };
    await writePdf([await pdf(["one"])], edit([page(0, { marks: [m] })]), async (t) => {
      asked = t;
      return new Uint8Array(png);
    });
    expect(asked).toBe("Привет");
  });
});

it("fills in a form", async () => {
  const src = await pdf(["form"], (d) => {
    const form = d.getForm();
    const [a] = d.getPages();
    if (!a) throw new Error();
    form.createTextField("name").addToPage(a);
    form.createCheckBox("agree").addToPage(a, { y: 100 });
    const pay = form.createRadioGroup("pay");
    pay.addOptionToPage("card", a, { y: 150 });
    pay.addOptionToPage("cash", a, { y: 180, rotate: degrees(0) });
    const city = form.createDropdown("city");
    city.setOptions(["Bern", "Lausanne"]);
    city.addToPage(a, { y: 220 });
  });
  const states = (await PDFDocument.load(src))
    .getForm()
    .getRadioGroup("pay")
    .acroField.getWidgets()
    .map((w) => w.getOnValue()?.decodeText() ?? "");
  const out = await writePdf(
    [src],
    edit([page(0)], { name: "Nora", agree: true, pay: states[1] as string, city: "Lausanne" }),
    noPicture,
  );
  const form = (await PDFDocument.load(out)).getForm();
  expect(form.getTextField("name").getText()).toBe("Nora");
  expect(form.getCheckBox("agree").isChecked()).toBe(true);
  expect(form.getRadioGroup("pay").getSelected()).toBe("cash");
  expect(form.getDropdown("city").getSelected()).toEqual(["Lausanne"]);
});

it("knows a certified signature", async () => {
  expect(isCertified(await openPdf(await pdf(["one"])))).toBe(false);
  const signed = await pdf(["one"], (d) => {
    d.catalog.set(PDFName.of("Perms"), d.context.obj({}));
  });
  expect(isCertified(await openPdf(signed))).toBe(true);
});
