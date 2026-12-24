import {
  ApiError,
  type FilesConflict,
  type FilesDone,
  type FilesOutcome,
  parentFilesPath,
  splitFilesPath,
  useFilesOps,
} from "@homy/core";
import { type ReactNode, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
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
import { errorMessage } from "@/lib/errors";

/** A file to upload and where it goes under the target folder (`a/b/name.txt`). */
export interface UploadFile {
  file: File;
  relative: string;
}

export interface Clipboard {
  mode: "copy" | "cut";
  paths: string[];
}

/** The `<space>` of a path: `shared`, `Ana` or `spaces/Grandparents`. */
export function spaceOf(path: string): string {
  const parts = splitFilesPath(path);
  return parts.slice(0, parts[0] === "spaces" ? 2 : 1).join("/");
}

/** Whether a folder is in the Files area (`<space>/Files/…`). */
export function inFilesArea(path: string): boolean {
  const space = spaceOf(path);
  return !!space && (path === `${space}/Files` || path.startsWith(`${space}/Files/`));
}

const base = (path: string) => splitFilesPath(path).at(-1) ?? "";

interface NameAsk {
  title: string;
  label: string;
  initial: string;
  confirm: string;
  resolve: (name: string | null) => void;
}

interface ConflictAsk {
  names: string[];
  /** Replace only works where files can be replaced. */
  canReplace: boolean;
  resolve: (c: FilesConflict | null) => void;
}

/**
 * What a member does to files from the page: clipboard, new folders, renames, moves and copies,
 * the Trash, uploads, ZIP files. Each change shows a toast with Undo; name clashes ask once.
 */
export function useFileActions(onDone?: (paths: string[]) => void) {
  const { t } = useTranslation();
  const ops = useFilesOps();
  const [clipboard, setClipboard] = useState<Clipboard | null>(null);
  const [nameAsk, setNameAsk] = useState<NameAsk | null>(null);
  const [conflictAsk, setConflictAsk] = useState<ConflictAsk | null>(null);
  const [busy, setBusy] = useState(false);
  const lastUndo = useRef<(() => Promise<unknown>) | null>(null);

  const fail = (e: unknown) => toast.error(errorMessage(e, t));
  const askName = (a: Omit<NameAsk, "resolve">) =>
    new Promise<string | null>((resolve) => setNameAsk({ ...a, resolve }));
  const askConflict = (names: string[], canReplace: boolean) =>
    new Promise<FilesConflict | null>((resolve) => setConflictAsk({ names, canReplace, resolve }));

  /** Say what happened, with Undo when it can be undone. */
  const report = (message: string, undo: (() => Promise<unknown>) | null, to: string[] = []) => {
    lastUndo.current = undo;
    onDone?.(to);
    toast.success(message, {
      action: undo
        ? {
            label: t("files.undo"),
            onClick: () => void runUndo(),
          }
        : undefined,
    });
  };
  const runUndo = async () => {
    const undo = lastUndo.current;
    if (!undo) return;
    lastUndo.current = null;
    try {
      await undo();
      toast.success(t("files.undone"));
    } catch (e) {
      fail(e);
    }
  };

  const tos = (done: FilesDone[]) => done.map((d) => d.to).filter((p): p is string => !!p);
  const trashIds = (done: FilesDone[]) => done.flatMap((d) => d.trash_ids);

  /** Undo a move: everything back to the folder it came from. */
  const moveBack = (done: FilesDone[]) => async () => {
    const byFolder = new Map<string, string[]>();
    for (const d of done) {
      if (!d.from || !d.to) continue;
      const back = parentFilesPath(d.from);
      byFolder.set(back, [...(byFolder.get(back) ?? []), d.to]);
    }
    for (const [folder, paths] of byFolder) {
      await ops.transfer(paths, folder, false, "keep_both");
    }
    const restored = trashIds(done);
    if (restored.length) await ops.restore(restored);
  };

  const transfer = async (paths: string[], target: string, copy: boolean) => {
    if (!paths.length) return;
    setBusy(true);
    try {
      let out: FilesOutcome = await ops.transfer(paths, target, copy, "ask");
      if (out.conflicts.length) {
        const choice = await askConflict(out.conflicts, inFilesArea(target));
        if (!choice) return;
        out = await ops.transfer(paths, target, copy, choice);
      }
      const made = out.done.filter((d) => d.to);
      if (!made.length) return;
      const count = made.length;
      if (copy) {
        report(t("files.copied", { count }), () => ops.remove(tos(made)), tos(made));
      } else {
        report(t("files.moved", { count }), moveBack(out.done), tos(made));
      }
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };

  const paste = async (target: string) => {
    if (!clipboard) return;
    const { mode, paths } = clipboard;
    if (mode === "cut") setClipboard(null);
    await transfer(paths, target, mode === "copy");
  };

  const newFolder = async (parent: string) => {
    const name = await askName({
      title: t("files.newFolder"),
      label: t("files.folderName"),
      initial: t("files.untitledFolder"),
      confirm: t("files.create"),
    });
    if (!name) return;
    try {
      const out = await ops.mkdir(parent, name);
      report(t("files.folderMade", { name }), () => ops.remove(tos(out.done)), tos(out.done));
    } catch (e) {
      fail(e);
    }
  };

  const rename = async (path: string) => {
    const old = base(path);
    const name = await askName({
      title: t("files.renameTitle", { name: old }),
      label: t("files.newName"),
      initial: old,
      confirm: t("itemMenu.rename"),
    });
    if (!name || name === old) return;
    try {
      const out = await ops.rename(path, name);
      const to = tos(out.done)[0];
      report(t("files.renamed", { name }), to ? () => ops.rename(to, old) : null, to ? [to] : []);
    } catch (e) {
      fail(e);
    }
  };

  const trash = async (paths: string[]) => {
    if (!paths.length) return;
    try {
      const out = await ops.remove(paths);
      const ids = trashIds(out.done);
      report(t("files.trashed", { count: paths.length }), () => ops.restore(ids));
    } catch (e) {
      fail(e);
    }
  };

  const compress = async (paths: string[], target: string) => {
    const first = paths[0];
    if (!first) return;
    const suggested =
      paths.length === 1 ? base(first).replace(/\.[^.]+$/, "") : base(parentFilesPath(first));
    const name = await askName({
      title: t("files.compressTitle"),
      label: t("files.zipName"),
      initial: suggested || "Archive",
      confirm: t("files.compressConfirm"),
    });
    if (!name) return;
    setBusy(true);
    const id = toast.loading(t("files.compressing"));
    try {
      const out = await ops.compress(paths, target, name);
      toast.dismiss(id);
      report(
        t("files.compressed", { name: base(tos(out.done)[0] ?? name) }),
        () => ops.remove(tos(out.done)),
        tos(out.done),
      );
    } catch (e) {
      toast.dismiss(id);
      fail(e);
    } finally {
      setBusy(false);
    }
  };

  const extract = async (path: string) => {
    setBusy(true);
    const id = toast.loading(t("files.extracting"));
    try {
      const out = await ops.extract(path);
      toast.dismiss(id);
      report(t("files.extracted"), () => ops.remove(tos(out.done)), tos(out.done));
    } catch (e) {
      toast.dismiss(id);
      fail(e);
    } finally {
      setBusy(false);
    }
  };

  /** Upload files one by one; names already taken are asked about once, at the end. */
  const upload = async (folder: string, files: UploadFile[]) => {
    if (!files.length) return;
    setBusy(true);
    const total = files.length;
    const id = toast.loading(t("files.uploading", { done: 0, total }));
    const made: string[] = [];
    const clashes: UploadFile[] = [];
    let failed = 0;
    const one = async (f: UploadFile, conflict: FilesConflict) => {
      try {
        const done = await ops.upload(folder, f.file, f.relative, conflict);
        if (done?.to) made.push(done.to);
      } catch (e) {
        if (e instanceof ApiError && e.status === 409 && conflict === "ask") clashes.push(f);
        else {
          failed++;
          toast.error(`${f.relative}: ${errorMessage(e, t)}`);
        }
      }
    };
    try {
      let n = 0;
      for (const f of files) {
        await one(f, "ask");
        n++;
        toast.loading(t("files.uploading", { done: n, total }), { id });
      }
      if (clashes.length) {
        toast.dismiss(id);
        const choice = await askConflict(
          clashes.map((c) => c.relative),
          inFilesArea(folder),
        );
        if (choice) for (const f of clashes) await one(f, choice);
      }
    } finally {
      toast.dismiss(id);
      setBusy(false);
      ops.refresh();
    }
    if (made.length) {
      // Only the files themselves go back: folders made on the way stay, empty.
      report(t("files.uploaded", { count: made.length }), () => ops.remove(made), made);
    } else if (!failed && !clashes.length) {
      toast.message(t("files.nothingUploaded"));
    }
  };

  const dialogs: ReactNode = (
    <>
      <NameDialog
        ask={nameAsk}
        onClose={(name) => {
          nameAsk?.resolve(name);
          setNameAsk(null);
        }}
      />
      <ConflictDialog
        ask={conflictAsk}
        onClose={(c) => {
          conflictAsk?.resolve(c);
          setConflictAsk(null);
        }}
      />
    </>
  );

  return {
    clipboard,
    copy: (paths: string[]) => {
      setClipboard({ mode: "copy", paths });
      toast.message(t("files.copiedToClipboard", { count: paths.length }));
    },
    cut: (paths: string[]) => {
      setClipboard({ mode: "cut", paths });
      toast.message(t("files.cutToClipboard", { count: paths.length }));
    },
    paste,
    transfer,
    newFolder,
    rename,
    trash,
    compress,
    extract,
    upload,
    undo: runUndo,
    canUndo: () => !!lastUndo.current,
    busy,
    dialogs,
  };
}

export type FileActions = ReturnType<typeof useFileActions>;

function NameDialog({
  ask,
  onClose,
}: {
  ask: NameAsk | null;
  onClose: (n: string | null) => void;
}) {
  const { t } = useTranslation();
  const [value, setValue] = useState("");
  const [shownFor, setShownFor] = useState<NameAsk | null>(null);
  if (ask !== shownFor) {
    setShownFor(ask);
    setValue(ask?.initial ?? "");
  }
  const name = value.trim();
  return (
    <Dialog open={!!ask} onOpenChange={(o) => !o && onClose(null)}>
      <DialogContent className="sm:max-w-md">
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (name) onClose(name);
          }}
        >
          <DialogHeader>
            <DialogTitle>{ask?.title}</DialogTitle>
            <DialogDescription className="sr-only">{ask?.label}</DialogDescription>
          </DialogHeader>
          <Input
            autoFocus
            aria-label={ask?.label}
            value={value}
            onChange={(e) => setValue(e.target.value)}
            onFocus={(e) => {
              // Select the name without its extension, as file managers do.
              const dot = e.target.value.lastIndexOf(".");
              e.target.setSelectionRange(0, dot > 0 ? dot : e.target.value.length);
            }}
          />
          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => onClose(null)}>
              {t("files.cancel")}
            </Button>
            <Button type="submit" disabled={!name || name.includes("/")}>
              {ask?.confirm}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function ConflictDialog({
  ask,
  onClose,
}: {
  ask: ConflictAsk | null;
  onClose: (c: FilesConflict | null) => void;
}) {
  const { t } = useTranslation();
  const names = ask?.names ?? [];
  return (
    <Dialog open={!!ask} onOpenChange={(o) => !o && onClose(null)}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{t("files.conflictTitle", { count: names.length })}</DialogTitle>
          <DialogDescription>{t("files.conflictBody", { count: names.length })}</DialogDescription>
        </DialogHeader>
        <ul className="max-h-40 overflow-y-auto rounded-lg bg-secondary/50 px-3 py-2 text-sm">
          {names.map((n) => (
            <li key={n} className="truncate">
              {n}
            </li>
          ))}
        </ul>
        <DialogFooter className="flex-wrap gap-2">
          <Button variant="ghost" onClick={() => onClose(null)}>
            {t("files.cancel")}
          </Button>
          <Button variant="outline" onClick={() => onClose("skip")}>
            {t("files.conflictSkip")}
          </Button>
          {ask?.canReplace && (
            <Button variant="outline" onClick={() => onClose("replace")}>
              {t("files.conflictReplace")}
            </Button>
          )}
          <Button onClick={() => onClose("keep_both")}>{t("files.conflictKeepBoth")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Files dropped from the computer, whole folders included. */
export async function droppedFiles(dt: DataTransfer): Promise<UploadFile[]> {
  const out: UploadFile[] = [];
  const entries = [...dt.items]
    .map((i) => (i.kind === "file" ? i.webkitGetAsEntry?.() : null))
    .filter((e): e is FileSystemEntry => !!e);
  if (!entries.length) {
    return [...dt.files].map((file) => ({ file, relative: file.name }));
  }
  const walk = async (entry: FileSystemEntry, prefix: string): Promise<void> => {
    if (entry.isFile) {
      const file = await new Promise<File>((res, rej) =>
        (entry as FileSystemFileEntry).file(res, rej),
      );
      out.push({ file, relative: `${prefix}${file.name}` });
      return;
    }
    if (!entry.isDirectory) return;
    const reader = (entry as FileSystemDirectoryEntry).createReader();
    // A directory reader gives its entries in batches until an empty one.
    for (;;) {
      const batch = await new Promise<FileSystemEntry[]>((res, rej) =>
        reader.readEntries(res, rej),
      );
      if (!batch.length) break;
      for (const e of batch) await walk(e, `${prefix}${entry.name}/`);
    }
  };
  for (const e of entries) await walk(e, "");
  // Hidden files of the operating system stay home.
  return out.filter(
    (f) => !f.relative.split("/").some((p) => p === ".DS_Store" || p === "Thumbs.db"),
  );
}

/** Files picked with an input (with `webkitdirectory`, they keep their folders). */
export function pickedFiles(list: FileList | null): UploadFile[] {
  return [...(list ?? [])].map((file) => ({
    file,
    relative: file.webkitRelativePath || file.name,
  }));
}

/** What an internal drag carries: Files paths. */
export const DRAG_TYPE = "application/x-homy-files";
