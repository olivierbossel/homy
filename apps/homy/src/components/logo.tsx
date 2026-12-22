import { cn } from "@/lib/utils";

/** Homy mark: a soft roof over a doorway, with the accent as the porch light. */
export function Logo({ className, withWord = true }: { className?: string; withWord?: boolean }) {
  return (
    <span className={cn("inline-flex items-center gap-2.5", className)}>
      <svg viewBox="0 0 32 32" className="size-8" aria-hidden="true">
        <rect width="32" height="32" rx="10" className="fill-primary" />
        <path
          d="M8.5 15.2 16 9l7.5 6.2V23a1 1 0 0 1-1 1h-4.2v-5.2h-4.6V24H9.5a1 1 0 0 1-1-1z"
          className="fill-primary-foreground"
        />
        <circle cx="16" cy="16.2" r="1.6" className="fill-brand" />
      </svg>
      {withWord && <span className="text-lg font-semibold tracking-tight">Homy</span>}
    </span>
  );
}
