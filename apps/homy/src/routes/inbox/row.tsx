import type { InboxEntry, InboxItem } from "@homy/core";
import { CircleHelp, Loader2 } from "lucide-react";
import type { ComponentProps, CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { SpaceMark } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import type { Act, Described } from "./kinds";

export const rowId = (id: string) => `inbox-${id}`;

/** Under this, the confidence has a mark beside its number. */
const UNSURE = 70;

/** How sure Homy is of a document: green when it is, red when it isn't, 0 when it recognized nothing. */
export function Score({ item, className }: { item: InboxItem; className?: string }) {
  const { t } = useTranslation();
  return (
    <span
      data-testid="confidence"
      className={cn(
        "confidence inline-flex shrink-0 items-center gap-1 rounded-full px-2 text-sm font-medium tabular-nums",
        className,
      )}
      style={{ "--score": item.score } as CSSProperties}
    >
      {item.score < UNSURE && <CircleHelp className="size-3.5" aria-hidden />}
      <span aria-hidden>{t("inbox.score", { value: item.score })}</span>
      <span className="sr-only">{t("inbox.sure", { value: item.score })}</span>
    </span>
  );
}

/** The answers of an entry: words where there is room, else only their icons. */
/** What refuses or removes is red (DESIGN.md → The Red Means Gone Rule). */
function look(act: Act, compact: boolean) {
  if (act.refuses || act.removes) return compact ? "destructive-ghost" : "destructive";
  if (act.main) return compact ? "outline" : "default";
  return compact ? "ghost" : "outline";
}

export function ActButtons({
  acts,
  title,
  onAct,
  compact = false,
}: {
  acts: Act[];
  title: string;
  onAct: (act: Act) => void;
  /** In a row: what is minor and the words leave when it is narrow. */
  compact?: boolean;
}) {
  const { t } = useTranslation();
  return (
    <div className={cn("flex shrink-0 items-center gap-1.5", !compact && "flex-wrap")}>
      {acts.map((act) => (
        <Button
          key={act.id}
          type="button"
          size={compact ? "sm" : "default"}
          variant={look(act, compact)}
          disabled={act.disabled}
          aria-label={t("inbox.actOn", { action: act.label, title })}
          onClick={() => onAct(act)}
          className={cn(
            compact && "@max-2xl/inbox:w-(--control-sm) @max-2xl/inbox:px-0",
            compact && act.minor && "@max-2xl/inbox:hidden",
          )}
        >
          <act.icon />
          <span className={cn(compact && "@max-2xl/inbox:sr-only")}>{act.label}</span>
        </Button>
      ))}
    </div>
  );
}

export function InboxRow({
  entry,
  shown,
  active,
  leaving,
  onOpen,
  onAct,
  ...li
}: {
  entry: InboxEntry;
  shown: Described;
  active: boolean;
  leaving: boolean;
  onOpen: () => void;
  onAct: (act: Act) => void;
} & ComponentProps<"li">) {
  const item = entry.thing.kind === "document" ? entry.thing.item : null;
  const reading = item?.status === "processing";
  const Icon = reading ? Loader2 : shown.icon;
  return (
    <li
      {...li}
      data-leaving={leaving || undefined}
      inert={leaving}
      className="grid grid-rows-[1fr] transition-[grid-template-rows,opacity] duration-200 ease-in data-leaving:grid-rows-[0fr] data-leaving:opacity-0 motion-reduce:transition-none"
    >
      <div className="min-h-0 overflow-hidden">
        <div
          className={cn(
            "flex items-center gap-2 pr-3 transition-colors hover:bg-accent/50",
            active && "bg-accent/70 hover:bg-accent/70",
          )}
        >
          <button
            type="button"
            id={rowId(entry.id)}
            onClick={onOpen}
            aria-current={active || undefined}
            className="flex min-w-0 flex-1 items-center gap-3 py-3.5 pl-4 text-left"
          >
            <span className="grid size-10 shrink-0 place-items-center rounded-2xl bg-secondary text-muted-foreground">
              <Icon
                className={cn("size-4.5", reading && "animate-spin")}
                strokeWidth={1.5}
                aria-hidden
              />
            </span>
            <span className="min-w-0 flex-1">
              <span className="block truncate font-medium">{shown.title}</span>
              <span className="mt-0.5 flex items-center gap-2 text-sm text-muted-foreground">
                {item?.status === "review" && <Score item={item} />}
                <span className="truncate tabular-nums">{shown.line.join(" · ")}</span>
                {item && <SpaceMark still spaceId={item.space_id} />}
              </span>
            </span>
            {shown.amount && (
              <span className="numeral shrink-0 text-base tabular-nums @max-2xl/inbox:hidden">
                {shown.amount}
              </span>
            )}
          </button>
          <ActButtons compact acts={shown.acts} title={shown.title} onAct={onAct} />
        </div>
      </div>
    </li>
  );
}
