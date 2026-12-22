import { cn } from "cn";

/**
 * A thin bar of how much of a limit is used, turning to the warning tone past 90%. Decorative: the
 * text next to it says the same in words.
 */
export function UsageBar({ share, className }: { share: number | null; className?: string }) {
  if (share == null) return null;
  const pct = Math.round(share * 100);
  return (
    <div
      aria-hidden
      className={cn("h-1.5 w-full overflow-hidden rounded-full bg-foreground/10", className)}
    >
      <div
        className={cn(
          "h-full rounded-full transition-[width] duration-500",
          share >= 0.9 ? "bg-destructive" : "bg-brand",
        )}
        style={{ width: `${Math.max(pct, share > 0 ? 2 : 0)}%` }}
      />
    </div>
  );
}
