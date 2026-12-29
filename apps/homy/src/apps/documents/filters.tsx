import { findTags, type TagCount } from "@homy/core";
import { ChevronDown, Tags, X } from "lucide-react";
import { type ComponentProps, type ReactNode, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { TOUCH } from "@/lib/keys";
import { cn } from "@/lib/utils";

/**
 * A filter of the list: a button that opens what to choose from and names what is chosen, in ink
 * once something is, with a cross to go back to everything.
 */
export function FilterPill({
  icon,
  active,
  resetLabel,
  onReset,
  className,
  children,
  ...props
}: ComponentProps<"button"> & {
  icon: ReactNode;
  active: boolean;
  resetLabel: string;
  onReset: () => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  return (
    <div
      ref={box}
      className={cn(
        "flex h-(--control) min-w-0 max-w-56 shrink-0 items-center rounded-full motion-safe:transition-colors",
        active ? "bg-primary text-primary-foreground" : "bg-secondary hover:bg-accent",
        className,
      )}
    >
      <button
        type="button"
        {...props}
        className={cn(
          "flex h-full min-w-0 flex-1 items-center gap-2 rounded-full pl-4 text-sm [&_svg]:size-4 [&_svg]:shrink-0",
          active ? "pr-1" : "pr-4",
        )}
      >
        {icon}
        <span className="truncate">{children}</span>
        {!active && <ChevronDown className="opacity-60" />}
      </button>
      {active && (
        <button
          type="button"
          aria-label={resetLabel}
          title={resetLabel}
          className="grid size-(--control) shrink-0 place-items-center rounded-full opacity-70 hover:opacity-100 motion-safe:animate-in motion-safe:fade-in-0"
          onClick={() => {
            // The cross goes: the focus stays on the filter.
            box.current?.querySelector("button")?.focus();
            onReset();
          }}
        >
          <X className="size-4" />
        </button>
      )}
    </div>
  );
}

/** Which tags the documents shown must have: any number of them, found by typing. */
export function TagFilter({
  tags,
  value,
  onChange,
}: {
  tags: TagCount[];
  value: string[];
  onChange: (tags: string[]) => void;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const list = useRef<HTMLDivElement>(null);
  const names = value.map((x) => `#${x}`);
  return (
    <Popover
      open={open}
      onOpenChange={(o) => {
        setOpen(o);
        if (o) setQuery("");
      }}
    >
      <PopoverTrigger asChild>
        <FilterPill
          icon={<Tags />}
          active={value.length > 0}
          resetLabel={t("docs.resetTags")}
          onReset={() => onChange([])}
          aria-label={value.length ? `${t("docs.tags")}: ${names.join(", ")}` : t("docs.tags")}
        >
          {value.length > 1 ? `${names[0]} +${value.length - 1}` : (names[0] ?? t("docs.tags"))}
        </FilterPill>
      </PopoverTrigger>
      <PopoverContent
        align="end"
        aria-label={t("docs.tags")}
        className="max-h-[min(26rem,var(--radix-popover-content-available-height))] w-72 max-w-[calc(100vw-1.5rem)] gap-0 overflow-hidden rounded-2xl p-0"
        onOpenAutoFocus={(e) => {
          if (!TOUCH) return;
          // The keyboard of a phone would cover the list: it waits for a tap on the field.
          e.preventDefault();
          (e.currentTarget as HTMLElement).focus();
        }}
      >
        <Command
          shouldFilter={false}
          label={t("docs.searchTags")}
          className="min-h-0 flex-1 rounded-none! bg-transparent"
        >
          <CommandInput
            value={query}
            onValueChange={(q) => {
              setQuery(q);
              list.current?.scrollTo({ top: 0 });
            }}
            placeholder={t("docs.searchTags")}
          />
          <CommandList
            ref={list}
            label={t("docs.tags")}
            aria-multiselectable
            className="max-h-none min-h-0 flex-1"
          >
            <CommandEmpty>{t("docs.noTagFound")}</CommandEmpty>
            <CommandGroup>
              {findTags(tags, query).map((x) => {
                const on = value.includes(x.tag);
                return (
                  <CommandItem
                    key={x.tag}
                    value={x.tag}
                    data-checked={on}
                    aria-checked={on}
                    onSelect={() =>
                      onChange(on ? value.filter((v) => v !== x.tag) : [...value, x.tag])
                    }
                  >
                    <span className="min-w-0 flex-1 truncate">#{x.tag}</span>
                    <span className="text-xs text-muted-foreground tabular-nums">{x.count}</span>
                  </CommandItem>
                );
              })}
            </CommandGroup>
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  );
}
