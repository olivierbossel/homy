import {
  editableFile,
  editorKind,
  type FilesFile,
  useFilesContent,
  useFilesDownload,
} from "@homy/core";
import { ChevronLeft, ChevronRight, Download, Pencil } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { openEditor } from "@/components/editor/store";
import { canPreview, FilePreview } from "@/components/file-preview";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { saveBlob } from "./save";

/** Larger files aren't fetched for a preview (text has its own, smaller, limit). */
const PREVIEW_MAX = 200 * 1024 * 1024;

/** Quick Look: a file's preview, with previous/next through the files of its folder. */
export function QuickLook({
  files,
  index,
  onIndex,
  onClose,
  size,
}: {
  /** The files of the folder, in display order. */
  files: FilesFile[];
  index: number | null;
  onIndex: (i: number) => void;
  onClose: () => void;
  size: (n: number) => string;
}) {
  const { t } = useTranslation();
  const download = useFilesDownload();
  const file = index === null ? null : (files[index] ?? null);
  const previewable = !!file && canPreview(file.mime, file.name) && file.size <= PREVIEW_MAX;
  const editable = !!file?.can_edit && !!editorKind(file.mime, file.name);
  const blob = useFilesContent(previewable ? file.id : null);
  const step = (d: number) => {
    if (index === null || files.length < 2) return;
    onIndex((index + d + files.length) % files.length);
  };
  const save = async () => {
    if (!file) return;
    try {
      saveBlob(await download.file(file.id), file.name);
    } catch {
      toast.error(t("files.unreadable"));
    }
  };

  return (
    <Dialog open={!!file} onOpenChange={(o) => !o && onClose()}>
      <DialogContent
        size="3xl"
        onKeyDown={(e) => {
          if (e.key === "ArrowRight") {
            e.preventDefault();
            step(1);
          } else if (e.key === "ArrowLeft") {
            e.preventDefault();
            step(-1);
          } else if (e.key === " " && (e.target as HTMLElement).tagName !== "VIDEO") {
            e.preventDefault();
            onClose();
          }
        }}
      >
        <DialogHeader>
          <DialogTitle className="truncate pr-6">{file?.name}</DialogTitle>
          <DialogDescription>
            {file &&
              [
                size(file.size),
                file.storage ?? t("files.homyServer"),
                file.encrypted ? t("files.encrypted") : null,
                files.length > 1
                  ? t("files.position", { n: (index ?? 0) + 1, total: files.length })
                  : null,
              ]
                .filter(Boolean)
                .join(" · ")}
          </DialogDescription>
        </DialogHeader>
        {!file ? null : !previewable ? (
          <p className="rounded-2xl bg-secondary p-6 text-center text-sm text-muted-foreground">
            {file.size > PREVIEW_MAX ? t("files.tooLarge") : t("files.noPreview")}
          </p>
        ) : blob.isError ? (
          <p className="rounded-2xl bg-secondary p-6 text-center text-sm text-muted-foreground">
            {t("files.unreadable")}
          </p>
        ) : (
          <FilePreview
            blob={blob.data}
            mime={blob.data?.type || file.mime}
            name={file.name}
            // Its title and its buttons stay in view, however low the window is.
            className="max-h-[min(65dvh,calc(84dvh-16rem))]"
          />
        )}
        <DialogFooter className="items-center sm:justify-between">
          <div className="flex gap-1">
            {files.length > 1 && (
              <>
                <Button
                  variant="ghost"
                  size="icon"
                  onClick={() => step(-1)}
                  aria-label={t("files.previous")}
                >
                  <ChevronLeft />
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  onClick={() => step(1)}
                  aria-label={t("files.next")}
                >
                  <ChevronRight />
                </Button>
              </>
            )}
          </div>
          <div className="flex flex-col-reverse gap-3 sm:flex-row">
            <Button
              variant={editable ? "outline" : "default"}
              onClick={() => void save()}
              disabled={!file}
            >
              <Download />
              {t("files.download")}
            </Button>
            {editable && (
              <Button onClick={() => openEditor(editableFile(file))}>
                <Pencil />
                {t("editor.edit")}
              </Button>
            )}
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
