import type { PDFDocument } from "@cantoo/pdf-lib";
import {
  ApiError,
  copyName,
  type EditableFile,
  listsVersions,
  takesCopies,
  useFileEdit,
} from "@homy/core";
import {
  Calendar,
  Check,
  Copy,
  FileOutput,
  FilePlus2,
  Highlighter,
  History,
  Loader2,
  type LucideIcon,
  Minus,
  Pencil,
  Plus,
  Redo2,
  RotateCwSquare,
  Signature,
  Trash2,
  Type,
  Undo2,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { type PointerEvent, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenuButton } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { ChangedDialog, LeaveDialog, useKeepTab } from "./asks";
import {
  boxed,
  CHECK,
  COLORS,
  CROSS,
  type EditPage,
  type Mark,
  type PdfEdit,
  type Turn,
  turnPages,
} from "./pdf/model";
import { Fields, MarkBox, PageCanvas, Strokes, scaled, viewOf } from "./pdf/page";
import { PagesGrid } from "./pdf/pages";
import { type PageViewport, type PDFPageProxy, readPdf } from "./pdf/read";
import { SignDialog, type Signing } from "./pdf/sign";
import { textPicture, textSize } from "./pdf/text";
import { isCertified, openPdf, ProtectedPdf, pictureAsPdf, writePdf } from "./pdf/write";
import { showVersions, useEditor } from "./store";

/** Tools: put something where the page is pressed, or draw on it. */
type Tool = "sign" | "text" | "date" | "check" | "cross" | "highlight" | "draw";
const TOOLS: [Tool, LucideIcon][] = [
  ["sign", Signature],
  ["text", Type],
  ["date", Calendar],
  ["check", Check],
  ["cross", X],
  ["highlight", Highlighter],
  ["draw", Pencil],
];
const COLOR_NAMES = ["colorBlack", "colorBlue", "colorRed"] as const;

interface Source {
  bytes: Uint8Array;
  pages: PDFPageProxy[];
}
interface Steps {
  past: PdfEdit[];
  now: PdfEdit;
  next: PdfEdit[];
  /** The gesture of the last change: its steps are undone together. */
  key?: string;
}
const NOTHING: Steps = { past: [], now: { pages: [], fields: {} }, next: [] };

const read = async (bytes: Uint8Array): Promise<Source> => {
  const doc = await readPdf(bytes);
  const pages = await Promise.all(
    Array.from({ length: doc.numPages }, (_, i) => doc.getPage(i + 1)),
  );
  return { bytes, pages };
};
const newId = () => crypto.randomUUID();
const pagesOf = (s: Source, source: number): EditPage[] =>
  s.pages.map((_, index) => ({ id: newId(), source, index, turned: 0, marks: [] }));

/**
 * The editor of PDFs, in a large window. One view to write on the pages (sign, text, marks,
 * the fields of a form), one to put the pages in order. The file is written on this device, and
 * saved like any other edit.
 */
export function PdfEditor({ initial, onClose }: { initial: EditableFile; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const { read: load, save, create } = useFileEdit();
  const [file, setFile] = useState(initial);
  const [sources, setSources] = useState<Source[]>([]);
  const [error, setError] = useState("");
  const [certified, setCertified] = useState(false);
  const [history, setHistory] = useState(NOTHING);
  const [first, setFirst] = useState<PdfEdit>(NOTHING.now);
  const [view, setView] = useState<"write" | "pages">("write");
  const [zoom, setZoom] = useState(1);
  const [tool, setTool] = useState<Tool | null>(null);
  const [signature, setSignature] = useState<Signing | null>(null);
  const [signing, setSigning] = useState(false);
  const [color, setColor] = useState<string>(COLORS[0]);
  const [selected, setSelected] = useState<string | null>(null);
  const [picked, setPicked] = useState(new Set<string>());
  const [saving, setSaving] = useState(false);
  const [adding, setAdding] = useState(false);
  const [asking, setAsking] = useState<"leave" | "changed" | "certified" | null>(null);
  const scroller = useRef<HTMLElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  const words = useRef<HTMLTextAreaElement>(null);
  const [room, setRoom] = useState(0);

  // Signatures are a member's; a visitor signs with the pen.
  const tools = file.app === "shared" ? TOOLS.filter(([name]) => name !== "sign") : TOOLS;

  const edit = history.now;
  const dirty = edit !== first;
  useKeepTab(dirty);

  const open = async (live = () => true as boolean) => {
    try {
      const got = await load(file);
      const bytes = new Uint8Array(await got.content.arrayBuffer());
      let doc: PDFDocument;
      try {
        doc = await openPdf(bytes);
      } catch (e) {
        throw new Error(t(e instanceof ProtectedPdf ? "pdf.protected" : "pdf.unreadable"));
      }
      const source = await read(bytes).catch(() => {
        throw new Error(t("pdf.unreadable"));
      });
      if (!live()) return;
      const now = { pages: pagesOf(source, 0), fields: {} };
      setCertified(isCertified(doc));
      setSources([source]);
      setFirst(now);
      setHistory({ past: [], now, next: [] });
      setFile(got.file);
      setError("");
    } catch (e) {
      if (live()) setError(errorMessage(e, t));
    }
  };
  const again = useRef(open);
  again.current = open;
  const restored = useEditor((s) => s.restored);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `restored` says to read it again
  useEffect(() => {
    let live = true;
    void again.current(() => live);
    return () => {
      live = false;
    };
  }, [restored]);

  // The pages are as wide as the window lets them.
  useEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setRoom(el.clientWidth));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const change = (next: PdfEdit, key?: string) =>
    setHistory((h) =>
      key && key === h.key
        ? { ...h, now: next, next: [] }
        : { past: [...h.past.slice(-99), h.now], now: next, next: [], key },
    );
  const undo = () =>
    setHistory((h) => {
      const now = h.past.at(-1);
      return now ? { past: h.past.slice(0, -1), now, next: [h.now, ...h.next] } : h;
    });
  const redo = () =>
    setHistory((h) => {
      const [now, ...next] = h.next;
      return now ? { past: [...h.past, h.now], now, next } : h;
    });

  const pageOf = (p: EditPage) => sources[p.source]?.pages[p.index];
  const setMarks = (page: string, marks: (m: Mark[]) => Mark[], key?: string) =>
    change(
      {
        ...edit,
        pages: edit.pages.map((p) => (p.id === page ? { ...p, marks: marks(p.marks) } : p)),
      },
      key,
    );
  const holder = edit.pages.find((p) => p.marks.some((m) => m.id === selected));
  const mark = holder?.marks.find((m) => m.id === selected);
  const update = (m: Mark, key?: string) =>
    holder && setMarks(holder.id, (all) => all.map((x) => (x.id === m.id ? m : x)), key);
  const remove = () => {
    if (!holder) return;
    setMarks(holder.id, (all) => all.filter((m) => m.id !== selected));
    setSelected(null);
    scroller.current?.focus();
  };

  const written = async (pages = edit.pages) => {
    const bytes = await writePdf(
      sources.map((s) => s.bytes),
      { pages, fields: edit.fields },
      textPicture,
    );
    return new Blob([bytes as BlobPart], { type: "application/pdf" });
  };
  const store = async (asCopy: boolean, sure = false) => {
    if (saving) return;
    const copy = asCopy || !!file.copyOnly;
    if (certified && !copy && !sure) return setAsking("certified");
    setSaving(true);
    setAsking(null);
    try {
      const content = await written();
      if (copy) {
        const name = copyName(file.name, (stem) => t("editor.copyName", { name: stem }));
        const title = file.title && t("editor.copyName", { name: file.title });
        const made = await create({ ...file, id: null, fileId: null, name, title }, content);
        toast.success(t("editor.copySaved", { name: made.name }));
      } else {
        await save(file, content);
        toast.success(t("editor.saved"));
      }
      onClose();
    } catch (e) {
      if (e instanceof ApiError && e.code === "changed") setAsking("changed");
      else toast.error(errorMessage(e, t));
    } finally {
      setSaving(false);
    }
  };
  const extract = async (ids: Set<string>) => {
    if (saving) return;
    setSaving(true);
    try {
      const content = await written(edit.pages.filter((p) => ids.has(p.id)));
      const name = copyName(file.name, (stem) => t("pdf.extractName", { name: stem }));
      const title = file.title && t("pdf.extractName", { name: file.title });
      const made = await create({ ...file, id: null, fileId: null, name, title }, content);
      toast.success(t("editor.copySaved", { name: made.name }));
      setPicked(new Set());
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setSaving(false);
    }
  };
  const add = async (files: File[]) => {
    setAdding(true);
    const more: Source[] = [];
    for (const f of files) {
      try {
        let bytes = new Uint8Array(await f.arrayBuffer());
        if (f.type.startsWith("image/")) bytes = new Uint8Array(await pictureAsPdf(bytes, f.type));
        else await openPdf(bytes);
        more.push(await read(bytes));
      } catch {
        toast.error(t("pdf.notAdded", { name: f.name }));
      }
    }
    setAdding(false);
    if (!more.length) return;
    setSources((s) => [...s, ...more]);
    const pages = more.flatMap((s, i) => pagesOf(s, sources.length + i));
    change({ ...edit, pages: [...edit.pages, ...pages] });
    setPicked(new Set(pages.map((p) => p.id)));
  };
  const turnAll = (ids: Set<string>) => change({ ...edit, pages: turnPages(edit.pages, ids, 90) });
  const deleteAll = (ids: Set<string>) => {
    change({ ...edit, pages: edit.pages.filter((p) => !ids.has(p.id)) });
    setPicked(new Set());
  };

  /** A new mark for the tool, its middle at this point of the page as it is shown. */
  const place = (
    what: Tool,
    page: EditPage,
    v: PageViewport,
    left: number,
    top: number,
    sign = signature,
  ) => {
    const base = { id: newId(), turn: v.rotation as Turn, x: 0, y: 0 };
    let made: Mark;
    if (what === "sign") {
      if (!sign) return;
      if ("name" in sign) {
        const size = 26;
        made = {
          ...base,
          kind: "text",
          text: sign.name,
          size,
          color: COLORS[0],
          script: true,
          ...textSize(sign.name, size, true),
        };
      } else {
        const width = Math.min(150, 60 * sign.ratio);
        made = {
          ...base,
          kind: "drawing",
          what: "signature",
          color: COLORS[0],
          line: 1.6,
          strokes: sign.strokes,
          width,
          height: width / sign.ratio,
        };
      }
    } else if (what === "check" || what === "cross")
      made = {
        ...base,
        kind: "drawing",
        what,
        color,
        line: 2,
        strokes: what === "check" ? CHECK : CROSS,
        width: 14,
        height: 14,
      };
    else if (what === "highlight") made = { ...base, kind: "highlight", width: 120, height: 16 };
    else {
      const text = what === "date" ? new Date().toLocaleDateString(i18n.language) : "";
      made = { ...base, kind: "text", text, size: 12, color, ...textSize(text, 12) };
    }
    // A text starts where it was pressed; the others are around that point.
    const dx = made.kind === "text" && !made.script ? 0 : (made.width * v.scale) / 2;
    const at = v.convertToPdfPoint(
      Math.max(0, left - dx),
      Math.max(0, top - (made.height * v.scale) / 2),
    ) as [number, number];
    made = { ...made, x: at[0], y: at[1] };
    // A text and its words are undone together.
    setMarks(
      page.id,
      (all) => [...all, made],
      made.kind === "text" ? `text-${made.id}` : undefined,
    );
    setSelected(made.id);
    // Ticks often come by several; the others once.
    if (what !== "check" && what !== "cross") setTool(null);
    requestAnimationFrame(() => {
      if (what === "text") words.current?.focus();
      else document.querySelector<HTMLElement>(`[data-mark="${made.id}"]`)?.focus();
    });
  };
  /** With the keyboard, a tool puts its mark in the middle of the page on screen. */
  const placeInMiddle = (what: Tool, sign?: Signing) => {
    const box = scroller.current?.getBoundingClientRect();
    if (!box) return;
    const middle = box.top + box.height / 2;
    const shown = [...document.querySelectorAll<HTMLElement>("[data-sheet]")].map((el) => ({
      el,
      r: el.getBoundingClientRect(),
    }));
    const near = shown.sort(
      (a, b) =>
        Math.max(a.r.top - middle, middle - a.r.bottom) -
        Math.max(b.r.top - middle, middle - b.r.bottom),
    )[0];
    const page = edit.pages.find((p) => p.id === near?.el.dataset.sheet);
    const proxy = page && pageOf(page);
    if (!near || !page || !proxy) return;
    const v = viewOf(proxy, page.turned, scaleOf(page, proxy));
    const top = Math.min(Math.max(middle - near.r.top, 20), v.height - 20);
    place(what, page, v, v.width / 2, top, sign);
  };
  const take = (what: Tool, byKeys: boolean) => {
    setSelected(null);
    if (what === "sign") {
      setTool(null);
      setSigning(true);
    } else if (byKeys && what !== "draw") placeInMiddle(what);
    else setTool(tool === what ? null : what);
  };

  const scaleOf = (p: EditPage, proxy: PDFPageProxy) =>
    (Math.min(Math.max(room - 32, 200), 860) / viewOf(proxy, p.turned, 1).width) * zoom;

  const canSave = !!sources.length && dirty && !saving;
  const hint =
    tool &&
    t(
      tool === "draw"
        ? "pdf.dragHint"
        : tool === "highlight"
          ? "pdf.dragHighlight"
          : "pdf.placeHint",
    );
  const labels = useMemo(
    () => ({
      signature: t("pdf.signature"),
      check: t("pdf.check"),
      cross: t("pdf.cross"),
      drawing: t("pdf.drawing"),
    }),
    [t],
  );
  const nameOf = (m: Mark, n: number) => {
    const what =
      m.kind === "highlight"
        ? t("pdf.highlight")
        : m.kind === "text"
          ? m.text || t("pdf.text")
          : labels[m.what];
    return t("pdf.markOn", { mark: what, n });
  };

  return (
    <Dialog open onOpenChange={(o) => !o && (dirty ? setAsking("leave") : onClose())}>
      <DialogContent
        size="work"
        showCloseButton={false}
        aria-describedby={undefined}
        data-testid="pdf-editor"
        className="flex flex-col bg-popover pb-[env(safe-area-inset-bottom)] text-popover-foreground"
        onEscapeKeyDown={(e) => {
          // First what is in hand, then the editor.
          if (!tool && !selected) return;
          e.preventDefault();
          setTool(null);
          setSelected(null);
        }}
        onKeyDown={(e) => {
          if (!(e.metaKey || e.ctrlKey) || e.altKey) return;
          const key = e.key.toLowerCase();
          if (key === "s") {
            if (canSave) void store(false);
          } else if (key === "z" && !(e.target as HTMLElement).matches("input, textarea"))
            e.shiftKey ? redo() : undo();
          else return;
          e.preventDefault();
        }}
      >
        <header className="flex items-center gap-2 border-b border-border p-3 pt-[max(0.75rem,env(safe-area-inset-top))]">
          <Button
            variant="ghost"
            size="icon"
            aria-label={t("editor.close")}
            onClick={() => (dirty ? setAsking("leave") : onClose())}
          >
            <X />
          </Button>
          <div className="min-w-0 flex-1">
            <DialogTitle className="truncate leading-normal">{file.name}</DialogTitle>
            <p className="truncate text-xs text-muted-foreground" aria-live="polite">
              {file.copyOnly ? t("editor.onlyCopy") : dirty && t("editor.unsaved")}
            </p>
          </div>
          <Button
            variant="ghost"
            size="icon"
            className="max-sm:hidden"
            aria-label={t("editor.undo")}
            disabled={!history.past.length}
            onClick={undo}
          >
            <Undo2 />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            className="max-sm:hidden"
            aria-label={t("editor.redo")}
            disabled={!history.next.length}
            onClick={redo}
          >
            <Redo2 />
          </Button>
          <ItemMenuButton
            label={t("itemMenu.actions", { name: file.name })}
            className="size-(--control)"
            actions={[
              {
                label: t("editor.undo"),
                icon: Undo2,
                disabled: !history.past.length,
                onSelect: undo,
              },
              {
                label: t("editor.redo"),
                icon: Redo2,
                disabled: !history.next.length,
                onSelect: redo,
              },
              takesCopies(file) && {
                label: t("editor.saveCopy"),
                icon: Copy,
                disabled: !canSave,
                onSelect: () => void store(true),
              },
              listsVersions(file) && {
                label: t("editor.versions"),
                icon: History,
                onSelect: () => showVersions(file),
              },
            ]}
          />
          <Button
            className="rounded-full px-5 aria-disabled:opacity-50"
            aria-disabled={!canSave}
            onClick={() => canSave && void store(false)}
          >
            {saving && <Loader2 className="animate-spin" />}
            {file.copyOnly ? t("editor.saveCopy") : t("editor.save")}
          </Button>
        </header>
        {/* biome-ignore lint/a11y/useKeyWithClickEvents: with the keyboard, Esc lets go of a mark */}
        <section
          ref={scroller}
          // biome-ignore lint/a11y/noNoninteractiveTabindex: the arrow keys scroll it
          tabIndex={0}
          aria-label={t("editor.content", { name: file.name })}
          className="relative min-h-0 flex-1 overflow-auto bg-secondary/60"
          onClick={() => setSelected(null)}
        >
          {error ? (
            <p role="alert" className="grid size-full place-items-center p-6 text-center">
              {error}
            </p>
          ) : !sources.length ? (
            <Loader2 className="absolute top-1/2 left-1/2 size-6 -translate-1/2 animate-spin text-muted-foreground" />
          ) : view === "pages" ? (
            <PagesGrid
              pages={edit.pages}
              pageOf={pageOf}
              picked={picked}
              onPick={setPicked}
              onMove={(pages) => pages !== edit.pages && change({ ...edit, pages })}
              onTurn={turnAll}
              onDelete={deleteAll}
              onExtract={takesCopies(file) ? (ids) => void extract(ids) : undefined}
            />
          ) : (
            <div className="flex w-max min-w-full flex-col items-center gap-4 p-4">
              {edit.pages.map((p, i) => {
                const proxy = pageOf(p);
                if (!proxy || !room) return null;
                const v = viewOf(proxy, p.turned, scaleOf(p, proxy));
                return (
                  <Sheet
                    key={p.id}
                    id={p.id}
                    proxy={proxy}
                    view={v}
                    // The fields of an added PDF become part of its pages.
                    form={p.source === 0}
                    label={t("pdf.page", { n: i + 1 })}
                    tool={tool}
                    color={color}
                    onPress={(x, y) => {
                      if (tool) place(tool, p, v, x, y);
                    }}
                    onDrawn={(strokes) => {
                      const b = boxed(strokes);
                      const [x, y] = v.convertToPdfPoint(b.x, b.y) as [number, number];
                      const size = {
                        width: b.width / v.scale,
                        height: b.height / v.scale,
                      };
                      const base = { id: newId(), turn: v.rotation as Turn, x, y, ...size };
                      const made: Mark =
                        tool === "highlight"
                          ? { ...base, kind: "highlight" }
                          : {
                              ...base,
                              kind: "drawing",
                              what: "drawing",
                              color,
                              line: 2,
                              strokes: b.strokes,
                            };
                      setMarks(p.id, (all) => [...all, made]);
                      if (tool === "highlight") setTool(null);
                    }}
                  >
                    {p.source === 0 && (
                      <Fields
                        proxy={proxy}
                        view={v}
                        values={edit.fields}
                        onChange={(name, value) =>
                          change(
                            { ...edit, fields: { ...edit.fields, [name]: value } },
                            `field-${name}`,
                          )
                        }
                      />
                    )}
                    {p.marks.map((m) => (
                      <MarkBox
                        key={m.id}
                        mark={m}
                        view={v}
                        label={nameOf(m, i + 1)}
                        selected={selected === m.id}
                        onSelect={() => setSelected(m.id)}
                        onChange={(next, key) =>
                          setMarks(p.id, (all) => all.map((x) => (x.id === m.id ? next : x)), key)
                        }
                        onRemove={remove}
                      />
                    ))}
                  </Sheet>
                );
              })}
            </div>
          )}
        </section>

        <footer className="grid gap-2 border-t border-border p-3">
          <div className="flex items-center justify-center gap-2">
            <Tabs
              value={view}
              onValueChange={(v) => {
                setView(v as typeof view);
                setTool(null);
                setSelected(null);
              }}
            >
              <TabsList>
                <TabsTrigger value="write">{t("pdf.write")}</TabsTrigger>
                <TabsTrigger value="pages">{t("pdf.pages")}</TabsTrigger>
              </TabsList>
            </Tabs>
            {view === "write" && (
              <div className="flex max-sm:hidden">
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={t("pdf.zoomOut")}
                  disabled={zoom <= 0.5}
                  onClick={() => setZoom((z) => z - 0.25)}
                >
                  <ZoomOut />
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={t("pdf.zoomIn")}
                  disabled={zoom >= 3}
                  onClick={() => setZoom((z) => z + 0.25)}
                >
                  <ZoomIn />
                </Button>
              </div>
            )}
          </div>
          {view === "pages" ? (
            <div className="flex min-h-(--control) flex-wrap items-center justify-center gap-2">
              {picked.size > 0 ? (
                <>
                  <span className="px-2 text-sm text-muted-foreground" aria-live="polite">
                    {t("pdf.picked", { count: picked.size })}
                  </span>
                  <Button variant="ghost" onClick={() => turnAll(picked)}>
                    <RotateCwSquare />
                    {t("pdf.turn")}
                  </Button>
                  {picked.size < edit.pages.length && (
                    <>
                      {takesCopies(file) && (
                        <Button
                          variant="ghost"
                          disabled={saving}
                          aria-label={t("pdf.extract", { count: picked.size })}
                          onClick={() => void extract(picked)}
                        >
                          <FileOutput />
                          <span className="max-md:hidden">
                            {t("pdf.extract", { count: picked.size })}
                          </span>
                        </Button>
                      )}
                      <Button
                        variant="ghost"
                        className="text-destructive"
                        onClick={() => deleteAll(picked)}
                      >
                        <Trash2 />
                        {t("pdf.deletePage", { count: picked.size })}
                      </Button>
                    </>
                  )}
                </>
              ) : (
                <>
                  <p className="text-sm text-muted-foreground max-sm:hidden">
                    {t("pdf.pagesHint")}
                  </p>
                  <Button
                    variant="outline"
                    disabled={!sources.length || adding}
                    title={t("pdf.addHint")}
                    onClick={() => picker.current?.click()}
                  >
                    {adding ? <Loader2 className="animate-spin" /> : <FilePlus2 />}
                    {t("pdf.add")}
                  </Button>
                </>
              )}
              <input
                ref={picker}
                type="file"
                multiple
                hidden
                data-testid="pdf-add"
                accept="application/pdf,image/jpeg,image/png"
                onChange={(e) => {
                  const files = [...(e.target.files ?? [])];
                  e.target.value = "";
                  if (files.length) void add(files);
                }}
              />
            </div>
          ) : mark ? (
            <div className="flex min-h-(--control) flex-wrap items-center justify-center gap-2">
              {mark.kind === "text" && (
                <Textarea
                  ref={words}
                  rows={1}
                  aria-label={t("pdf.yourText")}
                  placeholder={t("pdf.yourText")}
                  className="min-h-(--control) flex-1 max-sm:basis-full sm:max-w-sm"
                  value={mark.text}
                  onChange={(e) =>
                    update(
                      {
                        ...mark,
                        text: e.target.value,
                        ...textSize(e.target.value, mark.size, mark.script),
                      },
                      `text-${mark.id}`,
                    )
                  }
                />
              )}
              {mark.kind !== "highlight" && (
                <ColorChoice value={mark.color} onChange={(c) => update({ ...mark, color: c })} />
              )}
              <div className="flex">
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={t("pdf.smaller")}
                  onClick={() => update(scaled(mark, 1 / 1.15))}
                >
                  <Minus />
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={t("pdf.larger")}
                  onClick={() => update(scaled(mark, 1.15))}
                >
                  <Plus />
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  className="text-destructive"
                  aria-label={t("pdf.remove")}
                  onClick={remove}
                >
                  <Trash2 />
                </Button>
              </div>
              <Button
                variant="secondary"
                onClick={() => {
                  setTool(null);
                  setSelected(null);
                }}
              >
                {t("pdf.done")}
              </Button>
            </div>
          ) : (
            <div className="flex min-h-(--control) flex-wrap items-center justify-center gap-1">
              {tools.map(([name, Icon]) => (
                <Button
                  key={name}
                  variant={tool === name ? "default" : "ghost"}
                  aria-label={t(`pdf.${name}`)}
                  aria-pressed={name === "sign" ? undefined : tool === name}
                  title={t(`pdf.${name}`)}
                  disabled={!sources.length}
                  className="max-md:size-(--control) max-md:p-0"
                  onClick={(e) => take(name, e.detail === 0)}
                >
                  <Icon />
                  <span className="max-md:hidden">{t(`pdf.${name}`)}</span>
                </Button>
              ))}
              {tool && tool !== "highlight" && tool !== "sign" && (
                <ColorChoice value={color} onChange={setColor} />
              )}
              {hint && (
                <p role="status" className="w-full text-center text-sm text-muted-foreground">
                  {hint}
                </p>
              )}
            </div>
          )}
        </footer>
      </DialogContent>

      {signing && (
        <SignDialog
          open
          onClose={() => setSigning(false)}
          onPick={(s) => {
            setSigning(false);
            setSignature(s);
            placeInMiddle("sign", s);
          }}
        />
      )}
      <LeaveDialog
        name={file.name}
        open={asking === "leave"}
        onStay={() => setAsking(null)}
        onLeave={onClose}
      />
      <ChangedDialog
        name={file.name}
        open={asking === "changed"}
        busy={saving}
        onStay={() => setAsking(null)}
        onReload={() => {
          setAsking(null);
          void open();
        }}
        onCopy={takesCopies(file) ? () => void store(true) : undefined}
      />
      <Dialog open={asking === "certified"} onOpenChange={(o) => !o && setAsking(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("pdf.certifiedTitle")}</DialogTitle>
            <DialogDescription>{t("pdf.certifiedBody")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              variant="ghost"
              className="rounded-full"
              disabled={saving}
              onClick={() => void store(false, true)}
            >
              {t("pdf.saveAnyway")}
            </Button>
            <Button className="rounded-full" disabled={saving} onClick={() => void store(true)}>
              {t("editor.saveCopy")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </Dialog>
  );
}

function ColorChoice({ value, onChange }: { value: string; onChange: (c: string) => void }) {
  const { t } = useTranslation();
  return (
    <div className="flex">
      {COLORS.map((c, i) => (
        <Button
          key={c}
          variant="ghost"
          size="icon"
          aria-label={t(`pdf.${COLOR_NAMES[i] ?? "colorBlack"}`)}
          aria-pressed={value === c}
          onClick={() => onChange(c)}
        >
          <span
            className={cn(
              "size-5 rounded-full border border-white/40",
              value === c && "ring-2 ring-foreground ring-offset-2 ring-offset-popover",
            )}
            style={{ background: c }}
          />
        </Button>
      ))}
    </div>
  );
}

/** A page to write on: it is pressed to put something, or drawn on. */
function Sheet({
  id,
  proxy,
  view,
  form,
  label,
  tool,
  color,
  onPress,
  onDrawn,
  children,
}: {
  id: string;
  proxy: PDFPageProxy;
  view: PageViewport;
  form: boolean;
  label: string;
  tool: Tool | null;
  color: string;
  onPress: (x: number, y: number) => void;
  /** One line, in pixels of the page; for the highlighter, two corners. */
  onDrawn: (strokes: number[][]) => void;
  children: React.ReactNode;
}) {
  const line = useRef<number[] | null>(null);
  const [drawn, setDrawn] = useState<number[] | null>(null);
  const drags = tool === "draw" || tool === "highlight";
  const at = (e: PointerEvent<HTMLElement>): [number, number] => {
    const r = e.currentTarget.getBoundingClientRect();
    return [
      Math.min(Math.max(e.clientX - r.left, 0), view.width),
      Math.min(Math.max(e.clientY - r.top, 0), view.height),
    ];
  };
  const end = () => {
    const d = line.current;
    line.current = null;
    setDrawn(null);
    // A press of the highlighter that didn't move marks nothing.
    if (d && (tool === "draw" || Math.abs((d[2] ?? 0) - (d[0] ?? 0)) > 4)) onDrawn([d]);
  };
  return (
    <PageCanvas proxy={proxy} view={view} forms={form}>
      <section aria-label={label} data-sheet={id} className="absolute inset-0">
        {children}
        {tool && (
          // biome-ignore lint/a11y/noStaticElementInteractions: with the keyboard, tools place in the middle
          // biome-ignore lint/a11y/useKeyWithClickEvents: with the keyboard, tools place in the middle
          <div
            data-testid="pdf-surface"
            className={cn("absolute inset-0 cursor-crosshair", drags && "touch-none")}
            onClick={(e) => {
              e.stopPropagation();
              if (drags) return;
              const r = e.currentTarget.getBoundingClientRect();
              onPress(e.clientX - r.left, e.clientY - r.top);
            }}
            onPointerDown={(e) => {
              if (!drags || e.button !== 0) return;
              e.currentTarget.setPointerCapture(e.pointerId);
              line.current = at(e);
              setDrawn(line.current);
            }}
            onPointerMove={(e) => {
              const d = line.current;
              if (!d) return;
              line.current = tool === "draw" ? [...d, ...at(e)] : [...d.slice(0, 2), ...at(e)];
              setDrawn(line.current);
            }}
            onPointerUp={end}
            onPointerCancel={() => {
              line.current = null;
              setDrawn(null);
            }}
          >
            {drawn &&
              (tool === "draw" ? (
                <Strokes
                  strokes={[drawn.map((v, i) => v / (i % 2 ? view.height : view.width))]}
                  width={view.width}
                  height={view.height}
                  color={color}
                  line={2 * view.scale}
                />
              ) : (
                drawn.length > 2 && (
                  <span
                    className="absolute bg-yellow-300/60"
                    style={{
                      left: Math.min(drawn[0] ?? 0, drawn[2] ?? 0),
                      top: Math.min(drawn[1] ?? 0, drawn[3] ?? 0),
                      width: Math.abs((drawn[2] ?? 0) - (drawn[0] ?? 0)),
                      height: Math.abs((drawn[3] ?? 0) - (drawn[1] ?? 0)),
                    }}
                  />
                )
              ))}
          </div>
        )}
      </section>
    </PageCanvas>
  );
}
