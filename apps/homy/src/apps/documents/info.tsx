import {
  type Document,
  type Folder,
  folderPath,
  formatBytes,
  formatDate,
  useDocumentFile,
  useSpaceWord,
} from "@homy/core";
import { File as FileIcon, FileText, ImageIcon, X } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { canPreview, FilePreview } from "@/components/file-preview";
import { AwaitingMark, useSpaceLabel } from "@/components/spaces";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { useMedia } from "@/lib/media";
import { useLeaving } from "@/lib/motion";
import { cn } from "@/lib/utils";

/** How long a click waits for a second one, in ms. */
const DOUBLE_CLICK_MS = 250;

/**
 * Which document's information is shown. The panel takes room from the list (or covers it), so the
 * first click waits for a second one before it opens: a double click never lands on the panel. Once
 * it is open, a click shows another document at once.
 */
export function useDocumentInfo() {
  const [id, setId] = useState<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const cancel = useCallback(() => clearTimeout(timer.current), []);
  useEffect(() => cancel, [cancel]);
  return {
    id,
    show: (next: string) => {
      cancel();
      if (id) setId(next);
      else timer.current = setTimeout(() => setId(next), DOUBLE_CLICK_MS);
    },
    /** A double click came: nothing more to open. */
    cancel,
    close: () => {
      cancel();
      setId(null);
    },
  };
}

export function fileIcon(mime: string) {
  if (mime.startsWith("image/")) return ImageIcon;
  if (mime === "application/pdf" || mime.startsWith("text/")) return FileText;
  return FileIcon;
}

/** A larger file is only fetched once it is opened. */
const PREVIEW_MAX = 20 * 1024 * 1024;

/** The button of a document in the list. */
export const rowId = (id: string) => `document-${id}`;

/** What Homy knows of a document: beside the list where there is room, else in a drawer. */
export function DocumentInfo({
  doc,
  folders,
  narrow,
  onOpen,
  onClose,
}: {
  doc: Document | undefined;
  folders: Folder[];
  /** The folder tree is there too, so the panel needs a wider window. */
  narrow: boolean;
  onOpen: (id: string) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const wide = useMedia("(min-width: 88rem)");
  const roomy = useMedia("(min-width: 72rem)");
  const beside = narrow ? wide : roomy;
  const { value: shown, leaving } = useLeaving((beside && doc) || null);
  const inDrawer = beside ? undefined : doc;
  return (
    <>
      {shown && (
        <aside
          aria-label={t("docs.info")}
          data-leaving={leaving || undefined}
          inert={leaving}
          className={cn(
            "makes-room shrink-0 self-stretch overflow-x-clip",
            leaving ? "w-0" : "w-84 motion-safe:starting:w-0",
          )}
        >
          <div className="panel side-panel moves-with-bar ml-4 grid w-80 gap-5 p-5">
            <div className="flex items-start gap-2">
              <h2 className="min-w-0 flex-1 pt-2 text-lg leading-tight font-medium break-words">
                {shown.title}
              </h2>
              <Button
                variant="ghost"
                size="icon"
                className="size-(--control-sm) shrink-0 rounded-full"
                aria-label={t("docs.closeInfo")}
                onClick={() => {
                  onClose();
                  document.getElementById(rowId(shown.id))?.focus({ preventScroll: true });
                }}
              >
                <X />
              </Button>
            </div>
            <Facts doc={shown} folders={folders} onOpen={onOpen} />
          </div>
        </aside>
      )}
      <Sheet open={!!inDrawer} onOpenChange={(o) => !o && onClose()}>
        <SheetContent side="right" className="overflow-y-auto">
          {inDrawer && (
            <>
              <SheetHeader>
                <SheetTitle className="pr-10 break-words">{inDrawer.title}</SheetTitle>
                <SheetDescription className="sr-only">{t("docs.info")}</SheetDescription>
              </SheetHeader>
              <div className="grid gap-5 px-6 pb-6">
                <Facts
                  doc={inDrawer}
                  folders={folders}
                  onOpen={(id) => {
                    onClose();
                    onOpen(id);
                  }}
                />
              </div>
            </>
          )}
        </SheetContent>
      </Sheet>
    </>
  );
}

/** The file in small, always in the same room so that nothing moves; its icon when it can't be shown. */
function SmallPreview({ doc }: { doc: Document }) {
  const fits = canPreview(doc.mime, doc.filename) && doc.size_bytes <= PREVIEW_MAX;
  const file = useDocumentFile(doc.id, fits);
  if (fits && !file.isError)
    return (
      <FilePreview
        key={doc.id}
        blob={file.data}
        mime={doc.mime}
        name={doc.filename}
        className="h-52 max-h-52"
      />
    );
  const Icon = fileIcon(doc.mime);
  return (
    <div className="grid h-52 place-items-center rounded-2xl bg-secondary/60">
      <Icon className="size-12 text-muted-foreground" strokeWidth={1.5} aria-hidden />
    </div>
  );
}

function Facts({
  doc,
  folders,
  onOpen,
}: {
  doc: Document;
  folders: Folder[];
  onOpen: (id: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const spaceWord = useSpaceWord();
  const spaceLabel = useSpaceLabel();
  const date = (iso: string) => formatDate(iso, i18n.language);
  return (
    <>
      <SmallPreview doc={doc} />
      <Button className="w-full rounded-full" onClick={() => onOpen(doc.id)}>
        <FileText />
        {t("docs.openFile")}
      </Button>
      <dl className="divide-y divide-border/60">
        <Fact label={t("docs.kind")}>{t(`kinds.${doc.kind}`)}</Fact>
        {doc.doc_date && <Fact label={t("docs.date")}>{date(doc.doc_date)}</Fact>}
        <Fact label={t("docs.folder")}>
          {doc.folder_id ? folderPath(folders, doc.folder_id) : t("docs.noFolder")}
        </Fact>
        <Fact label={t("docs.space")}>
          {doc.awaiting_approval ? <AwaitingMark label /> : spaceLabel(spaceWord(doc.space_id))}
        </Fact>
        {doc.tags.length > 0 && (
          <Fact label={t("docs.tags")}>
            <span className="flex flex-wrap gap-1">
              {doc.tags.map((tag) => (
                <Badge
                  key={tag}
                  variant="secondary"
                  className="max-w-full rounded-full font-normal"
                >
                  <span className="truncate">#{tag}</span>
                </Badge>
              ))}
            </span>
          </Fact>
        )}
        <Fact label={t("docs.file")}>{doc.filename}</Fact>
        <Fact label={t("files.infoSize")}>{formatBytes(doc.size_bytes, i18n.language)}</Fact>
        <Fact label={t("files.infoAdded")}>{date(doc.created_at)}</Fact>
        {doc.notes && (
          <Fact label={t("docs.notes")}>
            <span className="whitespace-pre-wrap">{doc.notes}</span>
          </Fact>
        )}
      </dl>
    </>
  );
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="grid grid-cols-[5.5rem_1fr] gap-3 py-2.5 text-sm">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="min-w-0 break-words">{children}</dd>
    </div>
  );
}
