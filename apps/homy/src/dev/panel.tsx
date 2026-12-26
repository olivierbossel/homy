import { X } from "lucide-react";
import type { ComponentType, ReactNode } from "react";
import { Button } from "@/components/ui/button";

/** A simulated device: a floating phone-sized window. Esc closes it. */
export function DevicePanel({
  name,
  detail,
  icon: Icon,
  onClose,
  children,
}: {
  name: string;
  detail?: string;
  icon: ComponentType<{ className?: string }>;
  onClose: () => void;
  children: ReactNode;
}) {
  return (
    <section
      aria-label={`${name} (simulated)`}
      onKeyDown={(e) => {
        if (e.key === "Escape" && !e.defaultPrevented) {
          e.stopPropagation();
          onClose();
        }
      }}
      className="pointer-events-auto flex h-[min(34rem,calc(100dvh-8rem))] w-full flex-col overflow-hidden rounded-3xl bg-popover text-sm text-popover-foreground shadow-xl ring-1 ring-border sm:w-80"
    >
      <header className="flex items-center gap-3 border-b px-4 py-3">
        <Icon className="size-4 shrink-0 text-muted-foreground" />
        <div className="min-w-0 flex-1">
          <h2 className="font-medium">{name}</h2>
          {detail && <p className="truncate text-xs text-muted-foreground">{detail}</p>}
        </div>
        <Button variant="ghost" size="icon-sm" onClick={onClose} aria-label={`Close ${name}`}>
          <X />
        </Button>
      </header>
      {children}
    </section>
  );
}

export function Notice({ children }: { children: ReactNode }) {
  return <div className="grid gap-2 border-b bg-secondary px-4 py-3 text-xs">{children}</div>;
}
