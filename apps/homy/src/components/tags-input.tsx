import { cleanTag, findTags, useTags } from "@homy/core";
import { cn } from "cn";
import { Plus, X } from "lucide-react";
import { useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Popover, PopoverAnchor, PopoverContent } from "@/components/ui/popover";

/**
 * The tags of a document: those it has, each with a cross, then a field that lists the household's
 * other tags as it is typed in, and makes a new one. Enter or a comma adds, Backspace in the empty
 * field takes the last one off. What is typed is kept when the focus leaves.
 */
export function TagsInput({
  id,
  value,
  onChange,
}: {
  id: string;
  value: string[];
  onChange: (tags: string[]) => void;
}) {
  const { t } = useTranslation();
  const listId = useId();
  const wrapper = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const known = useTags().data ?? [];
  const [draft, setDraft] = useState("");
  const [open, setOpen] = useState(false);
  /** The option the arrow keys are on; none until the member types or moves to one. */
  const [active, setActive] = useState(-1);

  const typed = cleanTag(draft);
  const found = findTags(known, draft).filter((x) => !value.includes(x.tag));
  const isNew = !!typed && !value.includes(typed) && !known.some((x) => x.tag === typed);
  const options = [
    ...found.map((x) => ({ tag: x.tag, count: x.count as number | undefined })),
    ...(isNew ? [{ tag: typed, count: undefined }] : []),
  ];
  const shown = open && options.length > 0;
  const current = shown ? options[active] : undefined;
  const optionId = (i: number) => `${listId}-${i}`;

  const type = (text: string) => {
    setDraft(text);
    setOpen(true);
    setActive(text.trim() ? 0 : -1);
  };
  const add = (tags: string[]) => {
    const next = [...new Set([...value, ...tags.map(cleanTag).filter(Boolean)])];
    if (next.length !== value.length) onChange(next);
    setDraft("");
    setActive(-1);
  };
  const remove = (tag: string) => {
    onChange(value.filter((x) => x !== tag));
    input.current?.focus();
  };
  const move = (to: number) => {
    setOpen(true);
    if (!options.length) return;
    const i = (to + options.length) % options.length;
    setActive(i);
    document.getElementById(optionId(i))?.scrollIntoView({ block: "nearest" });
  };

  return (
    <Popover open={shown} onOpenChange={(o) => !o && setOpen(false)}>
      <PopoverAnchor asChild>
        {/* biome-ignore lint/a11y/noStaticElementInteractions: a click beside the tags goes to the field */}
        <div
          ref={wrapper}
          className="flex min-h-11 min-w-0 cursor-text flex-wrap items-center gap-1.5 rounded-xl border border-input px-1.5 py-1 dark:bg-input/30"
          onMouseDown={(e) => {
            if (e.target !== e.currentTarget) return;
            e.preventDefault();
            input.current?.focus();
            setOpen(true);
          }}
        >
          {value.map((tag) => (
            <span
              key={tag}
              className="flex h-(--control-xs) max-w-full items-center rounded-full bg-secondary pl-3 text-sm motion-safe:animate-in motion-safe:fade-in-0 motion-safe:zoom-in-95"
            >
              <span className="truncate">#{tag}</span>
              <button
                type="button"
                data-compact
                aria-label={t("docs.removeTagNamed", { tag })}
                className="grid size-(--control-xs) shrink-0 place-items-center rounded-full text-muted-foreground hover:text-foreground"
                onClick={() => remove(tag)}
              >
                <X className="size-3.5" />
              </button>
            </span>
          ))}
          <input
            ref={input}
            id={id}
            data-compact
            value={draft}
            placeholder={value.length ? undefined : t("docs.tagsHint")}
            className="h-(--control-xs) min-w-20 flex-1 rounded-lg bg-transparent px-2.5 text-sm placeholder:text-muted-foreground"
            role="combobox"
            autoComplete="off"
            autoCapitalize="off"
            aria-autocomplete="list"
            aria-haspopup="listbox"
            aria-expanded={shown}
            aria-controls={shown ? listId : undefined}
            aria-activedescendant={current ? optionId(active) : undefined}
            onClick={() => setOpen(true)}
            onChange={(e) => {
              const parts = e.target.value.split(",");
              const rest = parts.pop() ?? "";
              if (parts.length) add(parts);
              type(rest);
            }}
            onBlur={() => {
              setOpen(false);
              if (typed) add([draft]);
            }}
            onKeyDown={(e) => {
              // An input method is composing: its keys are not ours.
              if (e.nativeEvent.isComposing) return;
              if (e.key === "ArrowDown") move(active + 1);
              else if (e.key === "ArrowUp") move(active < 0 ? -1 : active - 1);
              else if (e.key === "Escape" && shown) {
                e.stopPropagation();
                setOpen(false);
              } else if (e.key === "Enter" && (current || typed)) add([current?.tag ?? draft]);
              else if (e.key === "Backspace" && !draft && value.length) {
                onChange(value.slice(0, -1));
              } else return;
              e.preventDefault();
            }}
          />
        </div>
      </PopoverAnchor>
      <PopoverContent
        role="presentation"
        align="start"
        className="w-(--radix-popover-trigger-width) min-w-56 gap-0 p-2"
        onOpenAutoFocus={(e) => e.preventDefault()}
        onCloseAutoFocus={(e) => e.preventDefault()}
        onInteractOutside={(e) => {
          if (e.target instanceof Node && wrapper.current?.contains(e.target)) e.preventDefault();
        }}
        // The field handles Escape itself.
        onEscapeKeyDown={(e) => e.preventDefault()}
        onMouseDown={(e) => e.preventDefault()}
        // In a dialog, only what is inside it scrolls: the list is outside, and scrolls all the same.
        onWheel={(e) => e.stopPropagation()}
        onTouchMove={(e) => e.stopPropagation()}
      >
        <div
          id={listId}
          role="listbox"
          aria-label={t("docs.tags")}
          className="max-h-[min(16rem,calc(var(--radix-popover-content-available-height)-1rem))] overflow-y-auto"
        >
          {options.map((x, i) => (
            // biome-ignore lint/a11y/useKeyWithClickEvents: the field handles the keys
            <div
              key={x.tag}
              id={optionId(i)}
              role="option"
              tabIndex={-1}
              aria-selected={i === active}
              className={cn(
                "flex min-h-(--control-sm) items-center gap-2 rounded-md px-3 py-2 text-sm select-none aria-selected:bg-muted",
              )}
              onMouseMove={() => setActive(i)}
              onClick={() => add([x.tag])}
            >
              {x.count === undefined && <Plus className="size-4 shrink-0 opacity-60" />}
              <span className="min-w-0 flex-1 truncate">
                {x.count === undefined ? t("docs.createTag", { tag: x.tag }) : `#${x.tag}`}
              </span>
              {x.count !== undefined && (
                <span className="text-xs text-muted-foreground tabular-nums">{x.count}</span>
              )}
            </div>
          ))}
        </div>
      </PopoverContent>
    </Popover>
  );
}
