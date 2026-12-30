import { type ReactNode, useRef } from "react";
import { useLeaving } from "@/lib/motion";
import { cn } from "@/lib/utils";

/**
 * What to do with the picked items, floating at the bottom (DESIGN.md → Long pages). `label` says how
 * many there are; without one the bar slides away.
 */
export function SelectionBar({ label, children }: { label: string | null; children: ReactNode }) {
  const { value, leaving } = useLeaving(label);
  // Once nothing is picked there is nothing to do: the bar leaves with what it had.
  const last = useRef(children);
  if (label !== null) last.current = children;
  if (value === null) return null;
  return (
    <div
      data-leaving={leaving || undefined}
      inert={leaving}
      className={cn(
        "moves fixed inset-x-0 bottom-24 z-30 flex justify-center px-4 lg:bottom-28 lg:left-74",
        leaving
          ? "pointer-events-none translate-y-8 opacity-0"
          : "motion-safe:starting:translate-y-8 motion-safe:starting:opacity-0",
      )}
    >
      {/* biome-ignore lint/a11y/useSemanticElements: buttons, not the fields of a form */}
      <div
        role="group"
        aria-label={value}
        className="flex min-w-0 items-center gap-2 rounded-full bg-popover p-1.5 pl-4 shadow-lg ring-1 ring-border"
      >
        <span className="shrink-0 text-sm tabular-nums">{value}</span>
        {last.current}
      </div>
    </div>
  );
}
