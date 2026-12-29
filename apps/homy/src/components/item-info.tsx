import { type LucideIcon, X } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { canPreview, FilePreview } from "@/components/file-preview";
import { Button } from "@/components/ui/button";

/** What the information of a file has in common, in Documents and in Files. */

/** How long a click waits for a second one, in ms. */
export const DOUBLE_CLICK_MS = 250;

/**
 * For what a click shows and a double click must not: it takes room or covers the list, so the
 * first click waits for a second one, which calls `cancel`.
 */
export function useAfterClick() {
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const cancel = useCallback(() => clearTimeout(timer.current), []);
  useEffect(() => cancel, [cancel]);
  const wait = useCallback(
    (run: () => void) => {
      cancel();
      timer.current = setTimeout(run, DOUBLE_CLICK_MS);
    },
    [cancel],
  );
  return { wait, cancel };
}

/** A larger file is only fetched once it is opened. */
const PREVIEW_MAX = 20 * 1024 * 1024;

export const previewsSmall = (mime: string, name: string, bytes: number) =>
  canPreview(mime, name) && bytes <= PREVIEW_MAX;

/** The file in small, always in the same room so that nothing moves; its icon when it can't be shown. */
export function SmallPreview({
  id,
  file,
  mime,
  name,
  fits,
  icon: Icon,
}: {
  id: string;
  file: { data: Blob | undefined; isError: boolean };
  mime: string;
  name: string;
  /** Whether it can be shown (`previewsSmall`). */
  fits: boolean;
  icon: LucideIcon;
}) {
  if (fits && !file.isError)
    return (
      <FilePreview key={id} blob={file.data} mime={mime} name={name} className="h-52 max-h-52" />
    );
  return (
    <div className="grid h-52 place-items-center rounded-2xl bg-secondary/60">
      <Icon className="size-12 text-muted-foreground" strokeWidth={1.5} aria-hidden />
    </div>
  );
}

/** The name of what the panel describes, and the button that closes it. */
export function InfoHeader({
  title,
  closeLabel,
  onClose,
}: {
  title: string;
  closeLabel?: string;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="flex items-start gap-2">
      <h2 className="min-w-0 flex-1 pt-2 text-lg leading-tight font-medium break-words">{title}</h2>
      <Button
        variant="ghost"
        size="icon"
        className="size-(--control-sm) shrink-0 rounded-full"
        aria-label={closeLabel ?? t("docs.closeInfo")}
        onClick={onClose}
      >
        <X />
      </Button>
    </div>
  );
}

export function Facts({ children }: { children: ReactNode }) {
  return <dl className="divide-y divide-border/60">{children}</dl>;
}

export function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="grid grid-cols-[5.5rem_1fr] gap-3 py-2.5 text-sm">
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="min-w-0 break-words">{children}</dd>
    </div>
  );
}
