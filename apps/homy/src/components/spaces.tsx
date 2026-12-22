import {
  SPACE_FILTERS,
  type Space,
  type SpaceFilter,
  useMe,
  useMembers,
  useOwnership,
} from "@homy/core";
import { cn } from "cn";
import { Clock, Lock, Users } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";

/** All · Mine · Family, above a list. */
export function SpaceFilterTabs({
  value,
  onChange,
  className,
}: {
  value: SpaceFilter;
  onChange: (v: SpaceFilter) => void;
  className?: string;
}) {
  const { t } = useTranslation();
  return (
    <Tabs value={value} onValueChange={(v) => onChange(v as SpaceFilter)} className={className}>
      <TabsList
        aria-label={t("spaces.show")}
        className="h-11 rounded-full bg-secondary p-1 ring-1 ring-border"
      >
        {SPACE_FILTERS.map((f) => (
          <TabsTrigger key={f} value={f}>
            {t(`spaces.${f}`)}
          </TabsTrigger>
        ))}
      </TabsList>
    </Tabs>
  );
}

/** "Save to: Mine / Family" in create and upload forms, with who will see it. */
export function SpacePicker({
  value,
  onChange,
  className,
}: {
  value: Space;
  onChange: (v: Space) => void;
  className?: string;
}) {
  const { t } = useTranslation();
  const child = useMe().data?.policy?.profile === "child";
  const hint =
    value === "family"
      ? t("spaces.familyHint")
      : t(child ? "spaces.mineChildHint" : "spaces.mineHint");
  return (
    <fieldset className={cn("grid gap-2", className)}>
      <legend className="mb-2 text-sm font-medium">{t("spaces.saveTo")}</legend>
      <div className="grid grid-cols-2 gap-1 rounded-full bg-secondary p-1 ring-1 ring-border">
        {(["family", "mine"] as const).map((s) => {
          const Icon = s === "family" ? Users : Lock;
          return (
            <button
              key={s}
              type="button"
              aria-pressed={value === s}
              onClick={() => onChange(s)}
              className={cn(
                "flex h-9 items-center justify-center gap-2 rounded-full text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-ring",
                value === s
                  ? "bg-foreground text-background"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              <Icon className="size-3.5" aria-hidden />
              {t(`spaces.${s}`)}
            </button>
          );
        })}
      </div>
      <p className="text-xs text-muted-foreground">{hint}</p>
    </fieldset>
  );
}

/**
 * A small lock on a private item. A guardian looking at a child's item also sees whose it is.
 * Renders nothing for Family items.
 */
export function PrivateMark({
  ownerId,
  className,
}: {
  ownerId: string | null | undefined;
  className?: string;
}) {
  const { t } = useTranslation();
  const ownership = useOwnership()(ownerId);
  const members = useMembers().data;
  if (ownership === "family") return null;
  const name =
    ownership === "other" ? members?.find((m) => m.user_id === ownerId)?.name : undefined;
  const label = name ? t("spaces.privateOf", { name }) : t("spaces.private");
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span
          role="img"
          aria-label={label}
          className={cn("inline-flex shrink-0 items-center gap-1 text-muted-foreground", className)}
        >
          <Lock className="size-3.5" aria-hidden />
          {name && <span className="text-xs">{name.split(" ")[0]}</span>}
        </span>
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  );
}

/** A child's upload waiting for a guardian to share it with the Family. */
export function AwaitingMark({
  className,
  label = false,
}: {
  className?: string;
  label?: boolean;
}) {
  const { t } = useTranslation();
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <span
          role="img"
          aria-label={t("spaces.awaiting")}
          className={cn("inline-flex shrink-0 items-center gap-1 text-muted-foreground", className)}
        >
          <Clock className="size-3.5" aria-hidden />
          {label && <span className="text-xs">{t("spaces.awaiting")}</span>}
        </span>
      </TooltipTrigger>
      <TooltipContent>{t("spaces.awaitingHint")}</TooltipContent>
    </Tooltip>
  );
}
