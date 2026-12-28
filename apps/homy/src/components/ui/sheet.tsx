import { cn } from "cn";
import { XIcon } from "lucide-react";
import { Dialog as SheetPrimitive } from "radix-ui";
import type * as React from "react";
import { Button } from "@/components/ui/button";

function Sheet({ ...props }: React.ComponentProps<typeof SheetPrimitive.Root>) {
  return <SheetPrimitive.Root data-slot="sheet" {...props} />;
}

function SheetTrigger({ ...props }: React.ComponentProps<typeof SheetPrimitive.Trigger>) {
  return <SheetPrimitive.Trigger data-slot="sheet-trigger" {...props} />;
}

function SheetClose({ ...props }: React.ComponentProps<typeof SheetPrimitive.Close>) {
  return <SheetPrimitive.Close data-slot="sheet-close" {...props} />;
}

function SheetPortal({ ...props }: React.ComponentProps<typeof SheetPrimitive.Portal>) {
  return <SheetPrimitive.Portal data-slot="sheet-portal" {...props} />;
}

function SheetOverlay({
  className,
  ...props
}: React.ComponentProps<typeof SheetPrimitive.Overlay>) {
  return (
    <SheetPrimitive.Overlay
      data-slot="sheet-overlay"
      className={cn(
        "fixed inset-0 z-50 bg-black/10 duration-100 supports-backdrop-filter:backdrop-blur-xs data-open:animate-in data-open:fade-in-0 data-closed:animate-out data-closed:fade-out-0",
        className,
      )}
      {...props}
    />
  );
}

/** How wide a side drawer may get; on a phone it takes the width of the screen, less its margins. */
const WIDTHS = {
  /** Leaves some of the page in sight on a phone. */
  sm: "w-[min(24rem,85vw)]",
  md: "w-[min(28rem,calc(100vw-1.5rem))]",
  lg: "w-[min(32rem,calc(100vw-1.5rem))]",
  xl: "w-[min(36rem,calc(100vw-1.5rem))]",
  "2xl": "w-[min(42rem,calc(100vw-1.5rem))]",
};

/** A drawer. It floats: space all around it and four round corners (DESIGN.md → Drawers). */
function SheetContent({
  className,
  children,
  side = "right",
  size = "sm",
  showCloseButton = true,
  overlayClassName,
  ...props
}: React.ComponentProps<typeof SheetPrimitive.Content> & {
  side?: "top" | "right" | "bottom" | "left";
  /** The width of a drawer on the left or the right. */
  size?: keyof typeof WIDTHS;
  showCloseButton?: boolean;
  overlayClassName?: string;
}) {
  return (
    <SheetPortal>
      <SheetOverlay className={overlayClassName} />
      <SheetPrimitive.Content
        data-slot="sheet-content"
        data-side={side}
        className={cn(
          "fixed z-50 flex flex-col gap-4 overflow-hidden rounded-3xl bg-popover text-sm text-popover-foreground shadow-lg ring-1 ring-foreground/10 outline-none transition duration-200 ease-in-out data-[side=bottom]:inset-x-3 data-[side=bottom]:bottom-[max(0.75rem,env(safe-area-inset-bottom))] data-[side=bottom]:max-h-[calc(100dvh-1.5rem)] data-[side=left]:top-[max(0.75rem,env(safe-area-inset-top))] data-[side=left]:bottom-[max(0.75rem,env(safe-area-inset-bottom))] data-[side=left]:left-[max(0.75rem,env(safe-area-inset-left))] data-[side=right]:top-[max(0.75rem,env(safe-area-inset-top))] data-[side=right]:right-[max(0.75rem,env(safe-area-inset-right))] data-[side=right]:bottom-[max(0.75rem,env(safe-area-inset-bottom))] data-[side=top]:inset-x-3 data-[side=top]:top-[max(0.75rem,env(safe-area-inset-top))] data-[side=top]:max-h-[calc(100dvh-1.5rem)] data-open:animate-in data-open:fade-in-0 data-[side=bottom]:data-open:slide-in-from-bottom-10 data-[side=left]:data-open:slide-in-from-left-10 data-[side=right]:data-open:slide-in-from-right-10 data-[side=top]:data-open:slide-in-from-top-10 data-closed:animate-out data-closed:fade-out-0 data-[side=bottom]:data-closed:slide-out-to-bottom-10 data-[side=left]:data-closed:slide-out-to-left-10 data-[side=right]:data-closed:slide-out-to-right-10 data-[side=top]:data-closed:slide-out-to-top-10",
          (side === "left" || side === "right") && WIDTHS[size],
          className,
        )}
        {...props}
      >
        {children}
        {showCloseButton && (
          <SheetPrimitive.Close data-slot="sheet-close" asChild>
            <Button variant="ghost" className="absolute top-3 right-3" size="icon-sm">
              <XIcon />
              <span className="sr-only">Close</span>
            </Button>
          </SheetPrimitive.Close>
        )}
      </SheetPrimitive.Content>
    </SheetPortal>
  );
}

function SheetHeader({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div data-slot="sheet-header" className={cn("flex flex-col gap-1 p-6", className)} {...props} />
  );
}

function SheetFooter({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      data-slot="sheet-footer"
      className={cn("mt-auto flex flex-col gap-3 p-6", className)}
      {...props}
    />
  );
}

function SheetTitle({ className, ...props }: React.ComponentProps<typeof SheetPrimitive.Title>) {
  return (
    <SheetPrimitive.Title
      data-slot="sheet-title"
      className={cn("font-heading text-base font-medium text-foreground", className)}
      {...props}
    />
  );
}

function SheetDescription({
  className,
  ...props
}: React.ComponentProps<typeof SheetPrimitive.Description>) {
  return (
    <SheetPrimitive.Description
      data-slot="sheet-description"
      className={cn("text-sm text-muted-foreground", className)}
      {...props}
    />
  );
}

export {
  Sheet,
  SheetClose,
  SheetContent,
  SheetDescription,
  SheetFooter,
  SheetHeader,
  SheetTitle,
  SheetTrigger,
};
