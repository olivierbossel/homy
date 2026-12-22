import { cn } from "@/lib/utils";

/** Homy mark: the twisted "H", with the wordmark beside it. */
export function Logo({ className, withWord = true }: { className?: string; withWord?: boolean }) {
  return (
    <span className={cn("inline-flex items-center gap-2", className)}>
      <img
        src="/logo.png"
        alt={withWord ? "" : "Homy"}
        width={32}
        height={32}
        className="size-8 object-contain"
        draggable={false}
      />
      {withWord && <span className="text-lg font-semibold tracking-tight">Homy</span>}
    </span>
  );
}
