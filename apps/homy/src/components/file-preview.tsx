import { useEffect, useMemo } from "react";
import { useTranslation } from "react-i18next";
import { Skeleton } from "@/components/ui/skeleton";
import { cn } from "@/lib/utils";

export function useObjectUrl(blob: Blob | undefined): string | undefined {
  const url = useMemo(() => (blob ? URL.createObjectURL(blob) : undefined), [blob]);
  useEffect(
    () => () => {
      if (url) URL.revokeObjectURL(url);
    },
    [url],
  );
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
