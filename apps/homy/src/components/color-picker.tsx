import { COLOR_NAMES, type Color, hueOf } from "@homy/core";
import type { CSSProperties } from "react";
import { useTranslation } from "react-i18next";
import { Legend } from "@/components/ui/label";
import { cn } from "@/lib/utils";

/** CSS variables for a color of the shared palette (calendars and address books), themed by the
 * `--cal-*` tokens: `--cal-bg`, `--cal-ink`, and `--cal-edge` between the two, a swatch's outline. */
export function colorStyle(color: string | null | undefined): CSSProperties {
  const h = hueOf(color);
  return {
    "--cal-bg": `oklch(var(--cal-bg-l) var(--cal-bg-c) ${h})`,
    "--cal-ink": `oklch(var(--cal-ink-l) var(--cal-ink-c) ${h})`,
    "--cal-edge": "color-mix(in oklch, var(--cal-bg), var(--cal-ink) 45%)",
  } as CSSProperties;
}

/** A calendar's or address book's color: a small square, light as its events. Spaces have no color. */
export function ColorSquare({ color, className }: { color: string; className?: string }) {
  return (
    <span
      aria-hidden
      data-color-square={color}
      style={colorStyle(color)}
      className={cn(
        "size-2.5 shrink-0 rounded-[3px] bg-(--cal-bg) ring-1 ring-(--cal-edge) ring-inset",
        className,
      )}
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
      <Legend>{t("colors.label")}</Legend>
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
              "size-(--control-sm) rounded-full border border-(--cal-edge) bg-(--cal-bg) ring-offset-2 ring-offset-background transition",
              value === k && "ring-2 ring-foreground",
            )}
          />
        ))}
      </div>
    </fieldset>
  );
}
