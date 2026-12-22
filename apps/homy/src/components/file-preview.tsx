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

export const canPreview = (mime: string) =>
  (mime.startsWith("image/") && mime !== "image/heic") || mime === "application/pdf";

/** Inline preview of an image or PDF blob. */
export function FilePreview({
  blob,
  mime,
  className,
}: {
  blob: Blob | undefined;
  mime: string;
  className?: string;
}) {
  const { t } = useTranslation();
  const url = useObjectUrl(blob);
  if (!canPreview(mime)) {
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
  if (!url) return <Skeleton className={cn("h-80 rounded-2xl", className)} />;
  return mime === "application/pdf" ? (
    <iframe
      src={url}
      title={t("docs.title")}
      className={cn("h-[28rem] w-full rounded-2xl bg-secondary", className)}
    />
  ) : (
    <img
      src={url}
      alt=""
      className={cn("max-h-[28rem] w-full rounded-2xl bg-secondary object-contain", className)}
    />
  );
}
