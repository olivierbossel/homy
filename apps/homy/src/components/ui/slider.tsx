import { cn } from "cn";
import { Slider as SliderPrimitive } from "radix-ui";
import type * as React from "react";

/** One value on a line. Name it with `label`; `valueText` is how screen readers say the value. */
function Slider({
  className,
  label,
  valueText,
  ...props
}: React.ComponentProps<typeof SliderPrimitive.Root> & { label: string; valueText?: string }) {
  return (
    <SliderPrimitive.Root
      data-slot="slider"
      className={cn(
        "relative flex h-(--control) w-full cursor-pointer touch-none items-center select-none data-disabled:cursor-default data-disabled:opacity-50",
        className,
      )}
      {...props}
    >
      <SliderPrimitive.Track
        data-slot="slider-track"
        className="relative h-1.5 w-full grow overflow-hidden rounded-full bg-secondary"
      />
      <SliderPrimitive.Thumb
        data-slot="slider-thumb"
        aria-label={label}
        aria-valuetext={valueText}
        className="relative block size-6 shrink-0 rounded-full border border-border bg-background shadow-sm after:absolute after:-inset-2.5 dark:bg-foreground"
      />
    </SliderPrimitive.Root>
  );
}

export { Slider };
