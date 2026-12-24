import { filesType } from "@homy/core";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Skeleton } from "@/components/ui/skeleton";
import { cn } from "@/lib/utils";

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
  if (kind === "text") return <TextPreview blob={blob} className={className} />;
  if (!url) return <Skeleton className={cn("h-80 rounded-2xl", className)} />;
  switch (kind) {
    case "pdf":
      return (
        <iframe
          src={url}
          title={t("docs.title")}
          className={cn("h-[28rem] w-full rounded-2xl bg-secondary", className)}
        />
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

function TextPreview({ blob, className }: { blob: Blob | undefined; className?: string }) {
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
