import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { type ItemKind, isItemKind } from "@/components/share/kinds";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";

/** The choice that filters nothing. */
export const ALL = "all";

/** What the address of the page holds. */
export interface SharedSearch {
  tab?: "homy";
  kind?: ItemKind;
  /** In Homy: one space. */
  space?: string;
  /** By link: those that don't work any more. */
  old?: boolean;
}

export const sharedSearch = (s: Record<string, unknown>): SharedSearch => ({
  tab: s.tab === "homy" ? "homy" : undefined,
  kind: isItemKind(s.kind) ? s.kind : undefined,
  space: typeof s.space === "string" && s.space ? s.space : undefined,
  old: s.old === true || undefined,
});

export type SharedFilters = Omit<SharedSearch, "tab"> & {
  set: (change: Partial<SharedSearch>) => void;
};

export function Filters({ children }: { children: ReactNode }) {
  return <div className="flex flex-wrap items-center gap-2">{children}</div>;
}

export function KindFilter({
  value,
  counts,
  onChange,
}: {
  value?: ItemKind;
  /** Those there are; the others aren't offered. */
  counts: { kind: string; count: number }[];
  onChange: (kind?: ItemKind) => void;
}) {
  const { t, i18n } = useTranslation();
  const kinds = counts
    .flatMap(({ kind, count }) => (isItemKind(kind) ? [{ kind, count }] : []))
    .concat(value && !counts.some((c) => c.kind === value) ? [{ kind: value, count: 0 }] : [])
    .map((k) => ({ ...k, label: t(`shared.kinds.${k.kind}`) }))
    .sort((a, b) => a.label.localeCompare(b.label, i18n.language));
  return (
    <Select value={value ?? ALL} onValueChange={(v) => onChange(isItemKind(v) ? v : undefined)}>
      <SelectTrigger aria-label={t("shared.kind")} className="max-w-56 rounded-full">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <SelectItem value={ALL}>{t("shared.allKinds")}</SelectItem>
        {kinds.map((k) => (
          <SelectItem key={k.kind} value={k.kind}>
            {k.label}{" "}
            <span className="text-muted-foreground tabular-nums">
              {k.count.toLocaleString(i18n.language)}
            </span>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

export function Empty({ children }: { children: ReactNode }) {
  return <p className="px-2 py-6 text-sm text-muted-foreground">{children}</p>;
}

export function Loading() {
  return (
    <div className="grid gap-2" aria-hidden>
      {[0, 1, 2].map((n) => (
        <Skeleton key={n} className="h-16 rounded-xl" />
      ))}
    </div>
  );
}
