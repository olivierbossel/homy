import {
  lookOf,
  SPACE_ICONS,
  type SpaceIconName,
  type SpaceInfo,
  type SpaceLook,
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
import { cn } from "@/lib/utils";
import { ColorPicker, colorStyle } from "./color-picker";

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
 * A space's badge: a small disc in its color with its icon. The only place a space's color shows.
 * It says nothing to screen readers: put the space's name beside it, or use `SpaceMark`.
 */
export function SpaceBadge({
  space,
  look = lookOf(space),
  className,
}: {
  space?: SpaceInfo;
  /** Instead of the space's own look, while one is being chosen. */
  look?: SpaceLook;
  className?: string;
}) {
  const Glyph = SPACE_GLYPHS[look.icon];
  return (
    <span
      aria-hidden
      data-space-badge={`${look.color} ${look.icon}`}
      style={colorStyle(look.color)}
      className={cn(
        "grid size-5 shrink-0 place-items-center rounded-full bg-(--cal-ink) text-background [&_svg]:size-[60%]!",
        className,
      )}
    >
      <Glyph strokeWidth={2.25} />
    </span>
  );
}

/**
 * A space's icon alone, in the color of the text around it: for pictures and chips, where a colored
 * disc would fight with the content. Like the badge, it says nothing to screen readers.
 */
export function SpaceGlyph({ space, className }: { space: SpaceInfo; className?: string }) {
  const look = lookOf(space);
  const Glyph = SPACE_GLYPHS[look.icon];
  return (
    <Glyph
      aria-hidden
      data-space-badge={`${look.color} ${look.icon}`}
      strokeWidth={2.25}
      className={cn("size-3.5 shrink-0", className)}
    />
  );
}

/** Choose a space's color and icon, with the badge as everyone will see it. */
export function LookPicker({
  value,
  onChange,
}: {
  value: SpaceLook;
  onChange: (look: SpaceLook) => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="grid gap-5">
      <ColorPicker value={value.color} onChange={(color) => onChange({ ...value, color })} />
      <fieldset className="grid gap-2">
        <legend className="mb-2 text-sm font-medium">{t("spaces.icon")}</legend>
        <div className="flex flex-wrap gap-2">
          {SPACE_ICONS.map((icon) => (
            <button
              key={icon}
              type="button"
              aria-pressed={value.icon === icon}
              aria-label={t(`spaces.icons.${icon}`)}
              onClick={() => onChange({ ...value, icon })}
              className={cn(
                "rounded-full ring-offset-2 ring-offset-background transition",
                value.icon === icon && "ring-2 ring-foreground",
              )}
            >
              <SpaceBadge look={{ ...value, icon }} className="size-9 [&_svg]:size-[45%]!" />
            </button>
          ))}
        </div>
      </fieldset>
    </div>
  );
}
