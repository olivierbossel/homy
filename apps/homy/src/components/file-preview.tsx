import { editorKind, filesType, hasPage } from "@homy/core";
import { lazy, Suspense, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Skeleton } from "@/components/ui/skeleton";
import { cn } from "@/lib/utils";
import { SealedPage } from "./sealed-page";

const Markdown = lazy(() => import("./markdown"));
const PdfPreview = lazy(() => import("./pdf-preview"));

/**
 * A URL for a blob, valid while the component is mounted. Made in the effect, so every mount
 * (including React's development re-mount, and a tile shown again with a cached blob) gets its
 * own URL instead of one already revoked.
 */
export function useObjectUrl(blob: Blob | undefined): string | undefined {
  const [url, setUrl] = useState<string>();
  useEffect(() => {
    if (!blob) {
      setUrl(undefined);
      return;
    }
    const u = URL.createObjectURL(blob);
    setUrl(u);
    return () => URL.revokeObjectURL(u);
  }, [blob]);
  return url;
}

/** Text is shown up to this size; larger files are only downloaded. */
const TEXT_MAX = 1024 * 1024;

/** What `FilePreview` shows for a file, from its type (and name, for text files without one). */
export function previewKind(mime: string, name = "") {
  const type = filesType(mime, name);
  if (type === "image") return mime === "image/heic" || mime === "image/heif" ? null : "image";
  if (type === "pdf" || type === "video" || type === "audio" || type === "text") return type;
  return null;
}

export const canPreview = (mime: string, name = "") => previewKind(mime, name) !== null;

/** Inline preview of an image, PDF, video, audio or text blob. */
export function FilePreview({
  blob,
  mime,
  name,
  className,
}: {
  blob: Blob | undefined;
  mime: string;
  /** The file name, to recognise text files sent without a text type. */
  name?: string;
  className?: string;
}) {
  const { t } = useTranslation();
  const url = useObjectUrl(blob);
  const kind = previewKind(mime, name);
  if (!kind) {
    return (
      <p
        className={cn(
          "rounded-2xl bg-secondary p-6 text-center text-sm text-muted-foreground",
          className,
        )}
      >
        {t("docs.noPreview")}
      </p>
    );
  }
  if (kind === "text")
    return <TextPreview blob={blob} mime={mime} name={name ?? ""} className={className} />;
  if (!url || !blob) return <Skeleton className={cn("h-80 rounded-2xl", className)} />;
  switch (kind) {
    case "pdf":
      return (
        <Suspense fallback={<Skeleton className={cn("h-[28rem] rounded-2xl", className)} />}>
          <PdfPreview
            blob={blob}
            className={className}
            fallback={
              <iframe
                src={url}
                title={t("editor.preview")}
                className={cn("h-[28rem] w-full rounded-2xl bg-secondary", className)}
              />
            }
          />
        </Suspense>
      );
    case "video":
      return (
        // biome-ignore lint/a11y/useMediaCaption: household videos have no captions
        <video
          src={url}
          controls
          playsInline
          className={cn("max-h-[28rem] w-full rounded-2xl bg-black", className)}
        />
      );
    case "audio":
      return (
        // biome-ignore lint/a11y/useMediaCaption: household recordings have no captions
        <audio src={url} controls className={cn("w-full", className)} />
      );
    default:
      return (
        <img
          src={url}
          alt=""
          className={cn("max-h-[28rem] w-full rounded-2xl bg-secondary object-contain", className)}
        />
      );
  }
}

function TextPreview({
  blob,
  mime,
  name,
  className,
}: {
  blob: Blob | undefined;
  mime: string;
  name: string;
  className?: string;
}) {
  const { t } = useTranslation();
  const [text, setText] = useState<string | null>(null);
  useEffect(() => {
    setText(null);
    if (!blob || blob.size > TEXT_MAX) return;
    let live = true;
    blob.text().then((s) => live && setText(s));
    return () => {
      live = false;
    };
  }, [blob]);
  if (blob && blob.size > TEXT_MAX) {
    return (
      <p
        className={cn(
          "rounded-2xl bg-secondary p-6 text-center text-sm text-muted-foreground",
          className,
        )}
      >
        {t("files.tooLarge")}
      </p>
    );
  }
  if (text === null) return <Skeleton className={cn("h-80 rounded-2xl", className)} />;
  if (hasPage(name))
    return (
      <SealedPage html={text} name={name} className={cn("h-[28rem] rounded-2xl", className)} />
    );
  if (editorKind(mime, name) === "markdown")
    return (
      <div className={cn("max-h-[28rem] overflow-auto rounded-2xl bg-secondary/50 p-6", className)}>
        <Suspense fallback={<Skeleton className="h-40" />}>
          <Markdown text={text} />
        </Suspense>
      </div>
    );
  return (
    <pre
      className={cn(
        "max-h-[28rem] overflow-auto rounded-2xl bg-secondary p-4 font-mono text-xs leading-relaxed whitespace-pre-wrap",
        className,
      )}
    >
      {text}
    </pre>
  );
}
