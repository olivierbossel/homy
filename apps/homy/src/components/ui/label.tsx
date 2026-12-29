import { cn } from "cn";
import { Label as LabelPrimitive } from "radix-ui";
import type * as React from "react";

/** The name of a field, a quiet caption above it. With `variant="choice"`, the text beside a checkbox
 *  or a switch, which is content to read (DESIGN.md → Field labels). */
function Label({
  className,
  variant = "field",
  ...props
}: React.ComponentProps<typeof LabelPrimitive.Root> & { variant?: "field" | "choice" }) {
  return (
    <LabelPrimitive.Root
      data-slot="label"
      className={cn(
        "flex items-center gap-2 leading-none select-none group-data-[disabled=true]:pointer-events-none group-data-[disabled=true]:opacity-50 peer-disabled:cursor-not-allowed peer-disabled:opacity-50",
        variant === "field" ? "text-xs font-normal text-muted-foreground" : "text-sm font-medium",
        className,
      )}
      {...props}
    />
  );
}

/** The name of a group of controls (`fieldset`): the same caption as a field's. */
function Legend({ className, ...props }: React.ComponentProps<"legend">) {
  return (
    <legend
      data-slot="legend"
      className={cn("mb-2 text-xs leading-none font-normal text-muted-foreground", className)}
      {...props}
    />
  );
}

export { Label, Legend };
