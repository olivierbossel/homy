import {
  iconOf,
  SPACE_ICON_CHOICES,
  type SpaceIconName,
  type SpaceInfo,
  useSpaceOf,
} from "@homy/core";
import {
  Baby,
  BookOpen,
  Briefcase,
  Gift,
  Heart,
  House,
  Lock,
  type LucideIcon,
  PawPrint,
  Plane,
  Star,
  Users,
  UsersRound,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { Legend } from "@/components/ui/label";
import { cn } from "@/lib/utils";

/** How each space icon is drawn. */
export const SPACE_GLYPHS: Record<SpaceIconName, LucideIcon> = {
  users: Users,
  group: UsersRound,
  lock: Lock,
  home: House,
  heart: Heart,
  gift: Gift,
  baby: Baby,
  plane: Plane,
  briefcase: Briefcase,
  paw: PawPrint,
  book: BookOpen,
  star: Star,
};

/**
 * A space's icon: in every app, the sign that an item is not the member's own, drawn while several
 * spaces are selected (ask `useIsMarked`, or use `SpaceMark`, which does). Gray by default,
 * it takes `className`'s color elsewhere (a selected tab, a photo). The member's own space has none:
 * nothing is drawn, or with `slot` an empty place that keeps the names of a list in line.
 * It says nothing to screen readers: put the space's name beside it, or use `SpaceMark`.
 */
export function SpaceIcon({
  space,
  slot = false,
  className,
}: {
  space: SpaceInfo | undefined;
  slot?: boolean;
  className?: string;
}) {
  const of = useSpaceOf();
  if (!space) return null;
  const size = cn("size-3.5 shrink-0", className);
  if (of(space.id).ownership === "mine")
    // A select's closed field has nothing to line up with.
    return slot ? (
      <span aria-hidden className={cn(size, "in-data-[slot=select-trigger]:hidden")} />
    ) : null;
  const icon = iconOf(space);
  const Glyph = SPACE_GLYPHS[icon];
  return (
    <Glyph
      aria-hidden
      data-space-icon={icon}
      strokeWidth={2}
      className={cn(size, !/\btext-/.test(className ?? "") && "text-muted-foreground")}
    />
  );
}

/** A space's icon on a soft disc, where the space itself is the subject: settings, its card. */
export function SpaceBadge({
  space,
  icon = iconOf(space),
  className,
}: {
  space?: SpaceInfo;
  /** Instead of the space's own, while one is being chosen. */
  icon?: SpaceIconName;
  className?: string;
}) {
  const of = useSpaceOf();
  if (space && of(space.id).ownership === "mine") return null;
  const Glyph = SPACE_GLYPHS[icon];
  return (
    <span
      aria-hidden
      data-space-badge={icon}
      className={cn(
        "grid size-9 shrink-0 place-items-center rounded-full bg-secondary text-foreground",
        className,
      )}
    >
      <Glyph className="size-4" strokeWidth={1.75} />
    </span>
  );
}

/** Choose a space's icon. */
export function IconPicker({
  value,
  onChange,
}: {
  value: SpaceIconName;
  onChange: (icon: SpaceIconName) => void;
}) {
  const { t } = useTranslation();
  return (
    <fieldset className="grid gap-2">
      <Legend>{t("spaces.icon")}</Legend>
      <div className="flex flex-wrap gap-2">
        {SPACE_ICON_CHOICES.map((icon) => (
          <button
            key={icon}
            type="button"
            aria-pressed={value === icon}
            aria-label={t(`spaces.icons.${icon}`)}
            onClick={() => onChange(icon)}
            className="rounded-full"
          >
            <SpaceBadge
              icon={icon}
              className={cn(
                "size-(--control-sm) transition-colors",
                value === icon && "bg-primary text-primary-foreground",
              )}
            />
          </button>
        ))}
      </div>
    </fieldset>
  );
}
