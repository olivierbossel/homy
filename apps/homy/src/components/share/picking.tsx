import type { MouseEvent } from "react";
import { useTranslation } from "react-i18next";
import { Checkbox } from "@/components/ui/checkbox";
import { useLeaving } from "@/lib/motion";
import { type Modifiers, pickKeys, pickMode } from "@/lib/selecting";
import { cn } from "@/lib/utils";

/** How a row takes part in a selection of several. */
export interface Picking {
  /** Items are being picked: rows show their checkbox instead of their buttons. */
  selecting: boolean;
  checked: boolean;
  /** Nothing can be done with it among others. */
  disabled?: boolean;
  pick: (how: "toggle" | "extend") => void;
}

/** What a row needs to be picked with a click; its buttons leave their place while it can be. */
export function pickRow(picking: Picking | undefined, className: string) {
  if (!picking) return { className };
  const { selecting, checked, disabled, pick } = picking;
  return {
    "data-picking": selecting || undefined,
    className: cn(
      className,
      "transition-colors data-picking:[&>button]:invisible data-picking:[&>button]:opacity-0 max-sm:data-picking:[&>button]:hidden",
      selecting && !disabled && "cursor-pointer select-none",
      checked && "bg-primary/12",
    ),
    onClick: (e: MouseEvent<HTMLElement>) => {
      const target = e.target as HTMLElement;
      // Not its own buttons, nor what their menus send here.
      if (!e.currentTarget.contains(target) || target.closest("button")) return;
      const how = pickMode(e, selecting);
      if (!how || disabled) return;
      // A Cmd/Ctrl + click on its link opens no tab.
      e.preventDefault();
      pick(how);
    },
  };
}

/** The checkbox of a row, which makes its own room. */
export function PickBox({ picking, name }: { picking?: Picking; name: string }) {
  const { t } = useTranslation();
  const shown = useLeaving(picking?.selecting ? true : null);
  if (!picking || !shown.value) return null;
  const pick = (e: Modifiers) => picking.pick(pickMode(e, true) ?? "toggle");
  return (
    <span
      data-leaving={shown.leaving || undefined}
      inert={shown.leaving}
      className="makes-room -mr-2 flex w-8 shrink-0 items-center data-leaving:w-0 data-leaving:overflow-clip motion-safe:starting:w-0"
    >
      <Checkbox
        checked={picking.checked}
        disabled={picking.disabled}
        aria-label={t("shared.selectItem", { name })}
        onClick={pick}
        {...pickKeys(pick)}
      />
    </span>
  );
}
