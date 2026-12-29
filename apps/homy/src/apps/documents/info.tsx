import {
  type Document,
  type Folder,
  folderPath,
  formatBytes,
  formatDate,
  useDocumentFile,
  useSpaceWord,
} from "@homy/core";
import { File as FileIcon, FileText, ImageIcon } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Fact,
  Facts,
  InfoHeader,
  previewsSmall,
  SmallPreview,
  useAfterClick,
} from "@/components/item-info";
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

/**
 * Which document's information is shown. The panel takes room from the list (or covers it), so the
 * first click waits for a second one before it opens: a double click never lands on the panel. Once
 * it is open, a click shows another document at once.
 */
export function useDocumentInfo() {
  const [id, setId] = useState<string | null>(null);
  const { wait, cancel } = useAfterClick();
  return {
    id,
    show: (next: string) => {
      cancel();
      if (id) setId(next);
      else wait(() => setId(next));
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
            <InfoHeader
              title={shown.title}
              onClose={() => {
                onClose();
                document.getElementById(rowId(shown.id))?.focus({ preventScroll: true });
              }}
            />
            <DocumentFacts doc={shown} folders={folders} onOpen={onOpen} />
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
                <DocumentFacts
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

function DocumentPreview({ doc }: { doc: Document }) {
  const fits = previewsSmall(doc.mime, doc.filename, doc.size_bytes);
  const file = useDocumentFile(doc.id, fits);
  return (
    <SmallPreview
      id={doc.id}
      file={file}
      mime={doc.mime}
      name={doc.filename}
      fits={fits}
      icon={fileIcon(doc.mime)}
    />
  );
}

function DocumentFacts({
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
      <DocumentPreview doc={doc} />
      <Button className="w-full rounded-full" onClick={() => onOpen(doc.id)}>
        <FileText />
        {t("docs.openFile")}
      </Button>
      <Facts>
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
      </Facts>
    </>
  );
}
