import * as pdfjs from "pdfjs-dist/legacy/build/pdf.mjs";
import worker from "pdfjs-dist/legacy/build/pdf.worker.min.mjs?url";

export type { PageViewport, PDFDocumentProxy, PDFPageProxy } from "pdfjs-dist";

pdfjs.GlobalWorkerOptions.workerSrc = worker;
// Served from the app itself (`pdfAssets` in vite.config.ts): fonts, and what reads scanned pages.
const from = (folder: string) => new URL(`/pdfjs/${folder}/`, window.location.href).href;

/** One worker reads every PDF: each new one would load and start the whole reader again. */
let shared: InstanceType<typeof pdfjs.PDFWorker> | undefined;
const reader = () => {
  if (!shared || shared.destroyed) shared = new pdfjs.PDFWorker();
  return shared;
};

/** Open a PDF to show it. The bytes are copied: the reader takes them away to its worker. */
export const readPdf = (bytes: Uint8Array) =>
  pdfjs.getDocument({
    worker: reader(),
    data: bytes.slice(),
    cMapUrl: from("cmaps"),
    standardFontDataUrl: from("standard_fonts"),
    wasmUrl: from("wasm"),
    iccUrl: from("iccs"),

    enableXfa: false,
  }).promise;

/** Stands for the moment a drawing was stopped, because its page is gone or changed size. */
export const isCancelled = (e: unknown) => e instanceof pdfjs.RenderingCancelledException;

/** The words of a page, placed over its drawing (`.pdf-words` in index.css). */
export const TextLayer = pdfjs.TextLayer;

/** Draw fields as a form does, without their boxes: the editor puts its own over them. */
export const FORMS = pdfjs.AnnotationMode.ENABLE_FORMS;
