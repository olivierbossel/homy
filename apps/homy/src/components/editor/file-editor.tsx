import {
  ApiError,
  copyName,
  type EditableFile,
  editorKind,
  fileExtension,
  hasPage,
  useFileEdit,
} from "@homy/core";
import { Copy, History, Loader2, Search, X } from "lucide-react";
import {
  lazy,
  type ReactNode,
  Suspense,
  useCallback,
  useDeferredValue,
  useEffect,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenuButton } from "@/components/item-menu";
import { SealedPage } from "@/components/sealed-page";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { errorMessage } from "@/lib/errors";
import { useMedia } from "@/lib/media";
import { cn } from "@/lib/utils";
import { CodeEditor, type CodeHandle } from "./code";
import { CsvEditor } from "./csv";
import { MarkdownTools } from "./markdown-tools";
import { showVersions, useEditor } from "./store";
import { decodeText, EDIT_MAX, encodeText, type TextFile } from "./text";

const Markdown = lazy(() => import("@/components/markdown"));

type Mode = "write" | "split" | "preview" | "table" | "text";
type Source = TextFile | "too-large" | "not-text" | { error: string };

/** The editor of text files, over the whole window: Markdown, code, tables and plain text. */
export function FileEditor({ initial, onClose }: { initial: EditableFile; onClose: () => void }) {
  const { t } = useTranslation();
  const { read, save, create } = useFileEdit();
  const wide = useMedia("(min-width: 64rem)");
  const [file, setFile] = useState(initial);
  const [name, setName] = useState(initial.name);
  const [source, setSource] = useState<Source | null>(
    initial.id ? null : { text: "", bom: false, crlf: false },
  );
  // Goes up when the text is read again, so the editors start over.
  const [round, setRound] = useState(0);
  const [text, setText] = useState("");
  const [saved, setSaved] = useState("");
  const [saving, setSaving] = useState(false);
  const [asking, setAsking] = useState<"leave" | "changed" | null>(null);
  const code = useRef<CodeHandle>(null);

  const kind = editorKind(file.mime, file.name) ?? "code";
  const twoSided = kind === "markdown" || hasPage(file.name);
  const [picked, setPicked] = useState<Mode | null>(null);
  const mode: Mode =
    kind === "csv"
      ? (picked ?? "table")
      : !twoSided
        ? "write"
        : picked === "split" && !wide
          ? "write"
          : (picked ?? (wide ? "split" : "write"));

  const loaded = source && typeof source === "object" && "text" in source ? source : null;
  const dirty = !!loaded && text !== saved;
  const now = useRef({ text, dirty, file });
  now.current = { text, dirty, file };

  const load = useCallback(
    async (f: EditableFile, live: () => boolean = () => true) => {
      if (f.size > EDIT_MAX) return setSource("too-large");
      try {
        const got = await read(f);
        const s =
          got.content.size > EDIT_MAX
            ? "too-large"
            : (decodeText(await got.content.arrayBuffer()) ?? "not-text");
        if (!live()) return;
        setFile(got.file);
        setSource(s);
        if (typeof s !== "string") {
          setText(s.text);
          setSaved(s.text);
          setRound((r) => r + 1);
        }
      } catch (e) {
        if (live()) setSource({ error: errorMessage(e, t) });
      }
    },
    [read, t],
  );
  const again = useRef(load);
  again.current = load;
  const restored = useEditor((s) => s.restored);
  // Read it when it opens, and when an earlier version came back.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `restored` says to read it again
  useEffect(() => {
    if (!now.current.file.id || now.current.dirty) return;
    let live = true;
    void again.current(now.current.file, () => live);
    return () => {
      live = false;
    };
  }, [restored]);

  // The browser asks before the tab closes with changes in it.
  useEffect(() => {
    if (!dirty) return;
    const on = (e: BeforeUnloadEvent) => e.preventDefault();
    window.addEventListener("beforeunload", on);
    return () => window.removeEventListener("beforeunload", on);
  }, [dirty]);

  /** The name to save a new file under: a name without an extension gets the usual one. */
  const newName = () => {
    const n = name.trim() || initial.name;
    return fileExtension(n) ? n : `${n}.${fileExtension(initial.name)}`;
  };

  const store = async (asCopy = false) => {
    if (!loaded || saving) return;
    const sent = text;
    if (!sent) return void toast.error(t("editor.empty"));
    const content = encodeText({ ...loaded, text: sent }, file.mime || "text/plain");
    setSaving(true);
    try {
      let done: EditableFile;
      if (file.id && !asCopy && !file.copyOnly) done = await save(file, content);
      else {
        const label = (stem: string) => t("editor.copyName", { name: stem });
        const as = file.id ? copyName(file.name, label) : newName();
        done = await create(
          { ...file, name: as, title: file.id && file.title ? label(file.title) : undefined },
          content,
        );
        toast.success(t("editor.copySaved", { name: done.name }));
      }
      setFile(done);
      setName(done.name);
      setSaved(sent);
      setAsking(null);
      // The name field of a new file is gone, with the focus it may have had.
      setTimeout(() => {
        if (document.activeElement === document.body) code.current?.focus();
      });
    } catch (e) {
      if (e instanceof ApiError && e.code === "changed") setAsking("changed");
      else toast.error(errorMessage(e, t));
    } finally {
      setSaving(false);
    }
  };

  const leave = () => {
    if (dirty) setAsking("leave");
    else onClose();
  };

  const shown = useDeferredValue(text);
  const canSave = !!loaded && !saving && (dirty || !file.id);

  const editor: ReactNode = loaded && (
    <CodeEditor
      key={round}
      ref={code}
      name={file.name}
      label={t("editor.content", { name: file.name })}
      value={text}
      onChange={setText}
      className="flex-1 overflow-hidden"
    />
  );

  return (
    <Dialog open onOpenChange={(o) => !o && leave()}>
      <DialogContent
        size="full"
        showCloseButton={false}
        aria-describedby={undefined}
        data-testid="file-editor"
        className="flex flex-col bg-popover pb-[max(var(--keyboard,0px),env(safe-area-inset-bottom))] text-popover-foreground"
        onOpenAutoFocus={(e) => e.preventDefault()}
        onEscapeKeyDown={(e) => {
          // Esc closes the search bar first.
          if ((e.target as HTMLElement).closest?.(".cm-search")) e.preventDefault();
        }}
        onKeyDown={(e) => {
          if ((e.metaKey || e.ctrlKey) && !e.altKey && e.key.toLowerCase() === "s") {
            e.preventDefault();
            if (canSave) void store();
          }
        }}
      >
        <header className="flex items-center gap-2 border-b border-border p-3 pt-[max(0.75rem,env(safe-area-inset-top))]">
          <Button variant="ghost" size="icon" aria-label={t("editor.close")} onClick={leave}>
            <X />
          </Button>
          <div className="min-w-0 flex-1">
            <DialogTitle className={cn("truncate leading-normal", !file.id && "sr-only")}>
              {file.name}
            </DialogTitle>
            {file.id ? (
              <p className="truncate text-xs text-muted-foreground" aria-live="polite">
                {file.copyOnly && loaded
                  ? t("editor.onlyCopy")
                  : dirty
                    ? t("editor.unsaved")
                    : loaded && t("editor.saved")}
              </p>
            ) : (
              <Input
                value={name}
                aria-label={t("editor.fileName")}
                className="max-w-80"
                onChange={(e) => setName(e.target.value)}
              />
            )}
          </div>
          {loaded && (twoSided || kind === "csv") && (
            <Tabs
              value={mode}
              onValueChange={(v) => setPicked(v as Mode)}
              className="max-sm:hidden"
            >
              <Modes csv={kind === "csv"} wide={wide} label={t("editor.view")} />
            </Tabs>
          )}
          <ItemMenuButton
            label={t("itemMenu.actions", { name: file.name })}
            className="size-(--control)"
            actions={[
              !!loaded &&
                mode !== "table" &&
                mode !== "preview" && {
                  label: t("editor.find"),
                  icon: Search,
                  // Once the menu has given the focus back.
                  onSelect: () => setTimeout(() => code.current?.search()),
                },
              !!loaded &&
                !!file.id && {
                  label: t("editor.saveCopy"),
                  icon: Copy,
                  disabled: saving,
                  onSelect: () => void store(true),
                },
              !!file.id &&
                !file.copyOnly && {
                  label: t("editor.versions"),
                  icon: History,
                  onSelect: () => showVersions(file),
                },
            ]}
          />
          {/* Never `disabled`: the focus would be lost each time it saved. */}
          <Button
            className="rounded-full px-5 aria-disabled:opacity-50"
            aria-disabled={!canSave}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => canSave && void store()}
          >
            {saving && <Loader2 className="animate-spin" />}
            {file.copyOnly && file.id ? t("editor.saveCopy") : t("editor.save")}
          </Button>
        </header>
        {loaded && (twoSided || kind === "csv") && (
          <Tabs
            value={mode}
            onValueChange={(v) => setPicked(v as Mode)}
            className="border-b border-border px-3 py-1.5 sm:hidden"
          >
            <Modes csv={kind === "csv"} wide={false} label={t("editor.view")} />
          </Tabs>
        )}

        {!source ? (
          <div className="grid gap-3 p-6">
            <Skeleton className="h-5 w-1/2" />
            <Skeleton className="h-5 w-3/4" />
            <Skeleton className="h-5 w-2/3" />
          </div>
        ) : !loaded ? (
          <p className="m-auto max-w-md p-6 text-center text-muted-foreground" role="alert">
            {source === "too-large"
              ? t("editor.tooLarge")
              : source === "not-text"
                ? t("editor.notText")
                : (source as { error: string }).error}
          </p>
        ) : mode === "table" ? (
          <CsvEditor key={round} name={file.name} value={text} onChange={setText} />
        ) : (
          <>
            {kind === "markdown" && mode !== "preview" && <MarkdownTools code={code} />}
            <div className="flex min-h-0 flex-1">
              {/* It stays while the preview is shown alone, with what Undo remembers. */}
              <div className={cn("flex min-w-0 flex-1", mode === "preview" && "hidden")}>
                {editor}
              </div>
              {(mode === "split" || mode === "preview") && (
                <div
                  className={cn(
                    "min-w-0 flex-1 overflow-y-auto",
                    mode === "split" && "border-l border-border",
                  )}
                >
                  {kind === "markdown" ? (
                    <Suspense>
                      <Markdown text={shown} className="mx-auto max-w-3xl p-6" />
                    </Suspense>
                  ) : (
                    <Page text={shown} name={file.name} />
                  )}
                </div>
              )}
            </div>
          </>
        )}
      </DialogContent>

      <Dialog open={asking === "leave"} onOpenChange={(o) => !o && setAsking(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("editor.leaveTitle")}</DialogTitle>
            <DialogDescription>{t("editor.leaveBody", { name: file.name })}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" className="rounded-full" onClick={() => setAsking(null)}>
              {t("editor.stay")}
            </Button>
            <Button variant="destructive" className="rounded-full" onClick={onClose}>
              {t("editor.leave")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
      <Dialog open={asking === "changed"} onOpenChange={(o) => !o && setAsking(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("editor.changedTitle")}</DialogTitle>
            <DialogDescription>{t("editor.changedBody", { name: file.name })}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              variant="ghost"
              className="rounded-full"
              disabled={saving}
              onClick={() => {
                setAsking(null);
                void load(file);
              }}
            >
              {t("editor.reload")}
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

function Modes({ csv, wide, label }: { csv: boolean; wide: boolean; label: string }) {
  const { t } = useTranslation();
  const modes: Mode[] = csv
    ? ["table", "text"]
    : wide
      ? ["write", "split", "preview"]
      : ["write", "preview"];
  return (
    <TabsList aria-label={label}>
      {modes.map((m) => (
        <TabsTrigger key={m} value={m}>
          {t(`editor.${m}`)}
        </TabsTrigger>
      ))}
    </TabsList>
  );
}

/** What an HTML or SVG file draws. A picture can't run scripts nor load anything. */
function Page({ text, name }: { text: string; name: string }) {
  const { t } = useTranslation();
  if (fileExtension(name) !== "svg")
    return (
      <div className="flex h-full flex-col">
        <SealedPage html={text} name={name} className="min-h-0 flex-1" />
        <p className="px-4 py-2 text-xs text-muted-foreground">{t("editor.sealed")}</p>
      </div>
    );
  return (
    <img
      src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(text)}`}
      alt={t("editor.pageTitle", { name })}
      className="size-full bg-white object-contain p-6"
    />
  );
}
