import { formatBytes, type Space, useSpaceOf, useSpaceWord } from "@homy/core";
import {
  File as FileIcon,
  FileText,
  Film,
  Image as ImageIcon,
  Plus,
  Upload,
  X,
} from "lucide-react";
import { type DragEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { SpacePicker } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { cn } from "@/lib/utils";

/** The space of the folder or album a page is in, when the member may add to it. */
export function useSpaceInside(spaceId: string | undefined): Space | undefined {
  const { space, ownership } = useSpaceOf()(spaceId);
  const word = useSpaceWord();
  return spaceId && space?.role === "edit" && ownership !== "other" ? word(spaceId) : undefined;
}

type Options = {
  title: string;
  /** Words of the page-wide drop target. */
  dropLabel: string;
  /** The confirm button: "Add 3 photos". */
  confirmLabel: (files: File[]) => string;
  /** The space picked when the window opens; undefined while it is not known yet. */
  space: Space | undefined;
  /** What files may be: the picker's `accept`, and the same test for drops and pastes. */
  accept?: string;
  accepts?: (file: File) => boolean;
  /** Some files were left out by `accepts`. */
  onRejected?: () => void;
  /** The album or folder the files go in, by name. */
  into?: string;
  onAdd: (files: File[], space: Space) => void;
};

/**
 * The window a page adds files with: choose, drop or paste them, see who will see them, confirm.
 * Dropping or pasting files anywhere on the page opens it, so nothing is sent before its space is
 * shown. Spread `dropProps` on the page's root and render `element` inside it.
 */
export function useAddFiles(options: Options): {
  open: () => void;
  dropProps: {
    onDragEnter: (e: DragEvent) => void;
    onDragLeave: (e: DragEvent) => void;
    onDragOver: (e: DragEvent) => void;
    onDrop: (e: DragEvent) => void;
  };
  element: ReactNode;
} {
  const [open, setOpen] = useState(false);
  const [files, setFiles] = useState<File[]>([]);
  const [dragging, setDragging] = useState(false);
  const depth = useRef(0);

  const add = (list: FileList | File[]) => {
    const all = Array.from(list);
    const fine = options.accepts ? all.filter(options.accepts) : all;
    if (fine.length < all.length) options.onRejected?.();
    if (!fine.length) return;
    // The same file picked twice is one file.
    const id = (f: File) => `${f.name} ${f.size} ${f.lastModified}`;
    setFiles((now) => {
      const seen = new Set(now.map(id));
      return [...now, ...fine.filter((f) => !seen.has(id(f)) && seen.add(id(f)))];
    });
    setOpen(true);
  };

  const latest = useRef({ add, open });
  latest.current = { add, open };
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const pasted = e.clipboardData;
      if (e.defaultPrevented || !pasted?.files.length) return;
      // Another window is in front, or text is being pasted where the member types.
      if (!latest.current.open && document.querySelector('[role="dialog"]')) return;
      const typing = (e.target as Element | null)?.closest?.("input, textarea, [contenteditable]");
      if (typing && pasted.types.includes("text/plain")) return;
      e.preventDefault();
      latest.current.add(pasted.files);
    };
    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, []);

  const drag = (kind: "enter" | "leave" | "over" | "drop") => (e: DragEvent) => {
    if (!e.dataTransfer.types.includes("Files")) return;
    e.preventDefault();
    if (kind === "enter") depth.current++;
    if (kind === "leave") depth.current--;
    if (kind === "drop") {
      depth.current = 0;
      add(e.dataTransfer.files);
    }
    setDragging(depth.current > 0);
  };

  return {
    open: () => {
      setFiles([]);
      setOpen(true);
    },
    dropProps: {
      onDragEnter: drag("enter"),
      onDragLeave: drag("leave"),
      onDragOver: drag("over"),
      onDrop: drag("drop"),
    },
    element: (
      <>
        {dragging && !open && (
          <div className="pointer-events-none fixed inset-3 z-40 grid place-items-center rounded-[1.25rem] border-2 border-dashed border-primary/40 bg-background/70 backdrop-blur-sm">
            <p className="flex items-center gap-2 text-lg font-medium">
              <Upload className="size-5" aria-hidden />
              {options.dropLabel}
            </p>
          </div>
        )}
        <Dialog
          open={open}
          onOpenChange={(o) => {
            setOpen(o);
            if (!o) setFiles([]);
          }}
        >
          {open && (
            <AddFiles
              {...options}
              files={files}
              dragging={dragging}
              onFiles={add}
              onRemove={(f) => setFiles((now) => now.filter((x) => x !== f))}
              onAdd={(list, space) => {
                setOpen(false);
                setFiles([]);
                options.onAdd(list, space);
              }}
            />
          )}
        </Dialog>
      </>
    ),
  };
}

function AddFiles({
  title,
  confirmLabel,
  space,
  accept,
  into,
  files,
  dragging,
  onFiles,
  onRemove,
  onAdd,
}: Options & {
  files: File[];
  dragging: boolean;
  onFiles: (files: FileList) => void;
  onRemove: (file: File) => void;
}) {
  const { t } = useTranslation();
  const inputRef = useRef<HTMLInputElement>(null);
  const chooseRef = useRef<HTMLButtonElement>(null);
  const confirmRef = useRef<HTMLButtonElement>(null);
  // Every opening starts from the default again: an earlier choice to share is never reused.
  const [picked, setPicked] = useState<Space | null>(null);
  const target = picked ?? space;
  const ready = files.length > 0 && !!target;
  return (
    <DialogContent
      size="lg"
      className="gap-5"
      onOpenAutoFocus={(e) => {
        // Opened by a drop or a paste, the files are there: what is left is to confirm.
        if (!ready) return;
        e.preventDefault();
        confirmRef.current?.focus();
      }}
    >
      <DialogHeader>
        <DialogTitle className="text-lg">{title}</DialogTitle>
        <DialogDescription className="sr-only">{t("addFiles.drop")}</DialogDescription>
      </DialogHeader>
      <DialogBody>
        <input
          ref={inputRef}
          type="file"
          multiple
          accept={accept}
          className="sr-only"
          tabIndex={-1}
          aria-label={title}
          data-testid="add-files"
          onChange={(e) => {
            if (e.target.files) onFiles(e.target.files);
            e.target.value = "";
          }}
        />
        {files.length > 0 && (
          <ul
            aria-label={t("addFiles.files")}
            className="-mx-1 grid max-h-64 gap-1 overflow-y-auto px-1"
          >
            {files.map((f) => (
              <FileRow
                key={`${f.name} ${f.size} ${f.lastModified}`}
                file={f}
                onRemove={() => {
                  onRemove(f);
                  chooseRef.current?.focus();
                }}
              />
            ))}
          </ul>
        )}
        <div
          className={cn(
            "grid justify-items-center rounded-2xl border-2 border-dashed text-center transition-colors",
            files.length ? "p-2" : "gap-3 px-6 py-10",
            dragging && "border-primary/50 bg-accent",
          )}
        >
          {files.length === 0 && (
            <>
              <Upload className="size-6 text-muted-foreground" strokeWidth={1.5} aria-hidden />
              {/* Nothing to drop or paste with a finger. */}
              <p className="text-sm text-pretty text-muted-foreground pointer-coarse:hidden">
                {t("addFiles.drop")}
              </p>
            </>
          )}
          <Button
            ref={chooseRef}
            type="button"
            variant={files.length ? "ghost" : "outline"}
            className={cn("rounded-full px-5", files.length ? "h-(--control-sm)" : "h-11")}
            onClick={() => inputRef.current?.click()}
          >
            {files.length > 0 && <Plus />}
            {t(files.length ? "addFiles.more" : "addFiles.choose")}
          </Button>
        </div>
        <SpacePicker value={target ?? "mine"} onChange={setPicked} />
        {into && (
          <p className="-mt-2 text-xs text-muted-foreground">
            {t("addFiles.into", { name: into })}
          </p>
        )}
      </DialogBody>
      <DialogFooter>
        <Button
          ref={confirmRef}
          className="h-11 rounded-full px-6"
          disabled={!ready}
          onClick={() => target && onAdd(files, target)}
        >
          {files.length ? confirmLabel(files) : title}
        </Button>
      </DialogFooter>
    </DialogContent>
  );
}

/** A file waiting to be added: what it looks like, its name and size, and a way to leave it out. */
function FileRow({ file, onRemove }: { file: File; onRemove: () => void }) {
  const { t, i18n } = useTranslation();
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    if (!file.type.startsWith("image/")) return;
    const u = URL.createObjectURL(file);
    setUrl(u);
    return () => URL.revokeObjectURL(u);
  }, [file]);
  const Icon = file.type.startsWith("image/")
    ? ImageIcon
    : file.type.startsWith("video/")
      ? Film
      : file.type === "application/pdf" || file.type.startsWith("text/")
        ? FileText
        : FileIcon;
  return (
    <li className="flex items-center gap-3 py-1">
      <span className="grid size-11 shrink-0 place-items-center overflow-hidden rounded-lg bg-secondary text-muted-foreground">
        {url ? (
          <img
            src={url}
            alt=""
            loading="lazy"
            decoding="async"
            className="size-full object-cover"
            // A browser that can't show the format (HEIC) gets the icon.
            onError={() => setUrl(null)}
          />
        ) : (
          <Icon className="size-5" strokeWidth={1.5} aria-hidden />
        )}
      </span>
      <span className="grid min-w-0 flex-1">
        <span className="truncate text-sm">{file.name}</span>
        <span className="text-xs text-muted-foreground tabular-nums">
          {formatBytes(file.size, i18n.language)}
        </span>
      </span>
      <Button
        variant="ghost"
        size="icon"
        className="size-(--control-sm) shrink-0 rounded-full text-muted-foreground"
        aria-label={t("addFiles.remove", { name: file.name })}
        onClick={onRemove}
      >
        <X />
      </Button>
    </li>
  );
}
