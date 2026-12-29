"use client";

import { cn } from "cn";
import { XIcon } from "lucide-react";
import { Dialog as DialogPrimitive } from "radix-ui";
import * as React from "react";
import { Button } from "@/components/ui/button";

function Dialog({ ...props }: React.ComponentProps<typeof DialogPrimitive.Root>) {
  return <DialogPrimitive.Root data-slot="dialog" {...props} />;
}

function DialogTrigger({ ...props }: React.ComponentProps<typeof DialogPrimitive.Trigger>) {
  return <DialogPrimitive.Trigger data-slot="dialog-trigger" {...props} />;
}

function DialogPortal({ ...props }: React.ComponentProps<typeof DialogPrimitive.Portal>) {
  return <DialogPrimitive.Portal data-slot="dialog-portal" {...props} />;
}

function DialogClose({ ...props }: React.ComponentProps<typeof DialogPrimitive.Close>) {
  return <DialogPrimitive.Close data-slot="dialog-close" {...props} />;
}

function DialogOverlay({
  className,
  ...props
}: React.ComponentProps<typeof DialogPrimitive.Overlay>) {
  return (
    <DialogPrimitive.Overlay
      data-slot="dialog-overlay"
      className={cn(
        "fixed inset-0 isolate z-50 bg-black/10 duration-100 supports-backdrop-filter:backdrop-blur-xs data-open:animate-in data-open:fade-in-0 data-closed:animate-out data-closed:fade-out-0",
        className,
      )}
      {...props}
    />
  );
}

/** How wide a dialog may get. */
const WIDTHS = {
  sm: "sm:[--dialog-width:24rem]",
  md: "sm:[--dialog-width:28rem]",
  lg: "sm:[--dialog-width:32rem]",
  xl: "sm:[--dialog-width:36rem]",
  "2xl": "sm:[--dialog-width:42rem]",
  "3xl": "sm:[--dialog-width:48rem]",
};

/** What had the focus when the dialog opened, noted before a field of the dialog takes it. */
function Opener({ of }: { of: React.RefObject<HTMLElement | null> }) {
  const [opener] = React.useState(() => {
    const el = document.activeElement as HTMLElement | null;
    // Opened from a menu, which closes: the focus goes back to the button of that menu.
    const button = el?.closest("[role=menu]")?.getAttribute("aria-labelledby");
    return button ? document.getElementById(button) : el;
  });
  React.useEffect(() => {
    of.current = opener;
  }, [of, opener]);
  return null;
}

/**
 * A dialog, over the content (DESIGN.md → The Modal Rule): centred in the window; on a
 * phone, a sheet that floats at the bottom, above the keyboard. Give it a `size`, never a
 * width, a height or a position. What may be long goes in a `DialogBody`, which scrolls between the
 * title and the footer.
 */
function DialogContent({
  className,
  children,
  size = "sm",
  showCloseButton = true,
  overlayClassName,
  onCloseAutoFocus,
  ...props
}: React.ComponentProps<typeof DialogPrimitive.Content> & {
  /**
   * `full` fills the window: a photo. `work` is for the editors and the scanner: the whole screen of a
   * phone, and on a computer a large window with the page still in view around it.
   */
  size?: keyof typeof WIDTHS | "full" | "work";
  showCloseButton?: boolean;
  overlayClassName?: string;
}) {
  const opener = React.useRef<HTMLElement | null>(null);
  return (
    <DialogPortal>
      <DialogOverlay className={overlayClassName} />
      <DialogPrimitive.Content
        data-slot="dialog-content"
        className={cn(
          "fixed z-50 text-sm outline-none data-open:animate-in data-open:fade-in-0 data-closed:animate-out data-closed:fade-out-0 motion-reduce:data-open:animate-none motion-reduce:data-closed:animate-none",
          size === "full"
            ? "inset-0 h-dvh w-screen duration-100"
            : size === "work"
              ? "flex flex-col overflow-hidden bg-popover text-popover-foreground duration-100 max-sm:inset-0 max-sm:h-dvh sm:top-1/2 sm:left-1/2 sm:h-[min(60rem,calc(100dvh-6rem))] sm:w-[min(80rem,calc(100vw-6rem))] sm:-translate-1/2 sm:rounded-3xl sm:ring-1 sm:ring-foreground/10 sm:data-open:zoom-in-95 sm:data-closed:zoom-out-95"
              : [
                  "flex flex-col gap-6 overflow-y-auto rounded-3xl bg-popover p-6 text-popover-foreground ring-1 ring-foreground/10 [&>:not([data-slot=dialog-body])]:shrink-0",
                  "max-sm:inset-x-3 max-sm:bottom-[calc(max(0.75rem,env(safe-area-inset-bottom))+var(--keyboard,0px))] max-sm:max-h-[calc(100dvh-1.5rem-env(safe-area-inset-top)-env(safe-area-inset-bottom)-var(--keyboard,0px))] max-sm:duration-200 max-sm:data-open:slide-in-from-bottom-10 max-sm:data-closed:slide-out-to-bottom-10",
                  "sm:top-1/2 sm:left-1/2 sm:max-h-[84dvh] sm:w-[min(var(--dialog-width),calc(100vw-3rem))] sm:-translate-x-1/2 sm:-translate-y-1/2 sm:duration-100 sm:data-open:zoom-in-95 sm:data-closed:zoom-out-95",
                  WIDTHS[size],
                ],
          className,
        )}
        onCloseAutoFocus={(e) => {
          onCloseAutoFocus?.(e);
          const el = opener.current;
          if (e.defaultPrevented || !el?.isConnected || el === document.body) return;
          // Radix only knows the way back to a `DialogTrigger`.
          e.preventDefault();
          el.dataset.focusReturns = "";
          el.focus({ preventScroll: true });
          delete el.dataset.focusReturns;
        }}
        {...props}
      >
        <Opener of={opener} />
        {children}
        {showCloseButton && (
          <DialogPrimitive.Close data-slot="dialog-close" asChild>
            <Button variant="ghost" className="absolute top-2 right-2" size="icon-sm">
              <XIcon />
              <span className="sr-only">Close</span>
            </Button>
          </DialogPrimitive.Close>
        )}
      </DialogPrimitive.Content>
    </DialogPortal>
  );
}

/** The buttons of an item, on one row even on a phone: Delete on the left (an icon there), Save last. */
function DialogActions({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <DialogFooter
      className={cn("flex-row items-center justify-end max-sm:py-4", className)}
      {...props}
    />
  );
}

/** The part of a dialog that scrolls when it is long; the title and the footer stay in view. */
function DialogBody({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div
      data-slot="dialog-body"
      className={cn(
        "relative -mx-6 -mt-3 -mb-6 grid min-h-0 grid-cols-[minmax(0,1fr)] content-start gap-6 overflow-y-auto px-6 pt-3 pb-6",
        className,
      )}
      {...props}
    />
  );
}

function DialogHeader({ className, ...props }: React.ComponentProps<"div">) {
  return (
    <div data-slot="dialog-header" className={cn("flex flex-col gap-2", className)} {...props} />
  );
}

function DialogFooter({
  className,
  showCloseButton = false,
  children,
  ...props
}: React.ComponentProps<"div"> & {
  showCloseButton?: boolean;
}) {
  return (
    <div
      data-slot="dialog-footer"
      className={cn(
        "-mx-6 -mb-6 flex flex-col-reverse gap-3 rounded-b-3xl border-t bg-muted/50 px-6 py-5 sm:flex-row sm:justify-end",
        className,
      )}
      {...props}
    >
      {children}
      {showCloseButton && (
        <DialogPrimitive.Close asChild>
          <Button variant="outline">Close</Button>
        </DialogPrimitive.Close>
      )}
    </div>
  );
}

function DialogTitle({ className, ...props }: React.ComponentProps<typeof DialogPrimitive.Title>) {
  return (
    <DialogPrimitive.Title
      data-slot="dialog-title"
      className={cn("font-heading text-base leading-none font-medium", className)}
      {...props}
    />
  );
}

function DialogDescription({
  className,
  ...props
}: React.ComponentProps<typeof DialogPrimitive.Description>) {
  return (
    <DialogPrimitive.Description
      data-slot="dialog-description"
      className={cn(
        "text-sm text-muted-foreground *:[a]:underline *:[a]:underline-offset-3 *:[a]:hover:text-foreground",
        className,
      )}
      {...props}
    />
  );
}

export {
  Dialog,
  DialogActions,
  DialogBody,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogOverlay,
  DialogPortal,
  DialogTitle,
  DialogTrigger,
};
