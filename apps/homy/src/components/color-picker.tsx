import { COLOR_NAMES, type Color, hueOf } from "@homy/core";
import type { CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/utils";

/** CSS variables `--cal-bg` and `--cal-ink` for a color of the shared palette (calendars, address
 * books, spaces), themed by the `--cal-*` tokens. */
export function colorStyle(color: string | null | undefined): CSSProperties {
  const h = hueOf(color);
  return {
    "--cal-bg": `oklch(var(--cal-bg-l) var(--cal-bg-c) ${h})`,
    "--cal-ink": `oklch(var(--cal-ink-l) var(--cal-ink-c) ${h})`,
  } as CSSProperties;
}

/** A calendar's or address book's color: a square, as dots are for spaces (`SpaceDot`). */
export function ColorSquare({ color, className }: { color: string; className?: string }) {
  return (
    <span
      aria-hidden
      data-color-square={color}
      style={colorStyle(color)}
      className={cn("size-2.5 shrink-0 rounded-[3px] bg-(--cal-ink)", className)}
    />
  );
}

/** The shared palette as swatches. */
export function ColorPicker({
  value,
  onChange,
}: {
  value: string | undefined;
  onChange: (color: Color) => void;
}) {
  const { t } = useTranslation();
  return (
    <fieldset className="grid gap-2">
      <legend className="mb-2 text-sm font-medium">{t("colors.label")}</legend>
      <div className="flex flex-wrap gap-2">
        {COLOR_NAMES.map((k) => (
          <button
            key={k}
            type="button"
            style={colorStyle(k)}
            aria-pressed={value === k}
            aria-label={t(`colors.${k}`)}
            onClick={() => onChange(k)}
            className={cn(
              "size-(--control-sm) rounded-full bg-(--cal-ink) ring-offset-2 ring-offset-background transition",
              value === k && "ring-2 ring-foreground",
            )}
          />
        ))}
      </div>
    </fieldset>
  );
}
