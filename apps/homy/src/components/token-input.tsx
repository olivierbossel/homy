import { filterTokens, insertToken, type Token, tokenAt } from "@homy/core";
import { cn } from "cn";
import { Braces } from "lucide-react";
import { type ComponentProps, useId, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Popover, PopoverAnchor, PopoverContent } from "@/components/ui/popover";

/**
 * A text field that accepts tokens such as `{year}`: typing `{`, or the button at its end, lists
 * those it takes; typing on filters them. The focus never leaves the field, so a caller that
 * saves on blur doesn't save half a token.
 */
export function TokenInput({
  value,
  onValueChange,
  tokens,
  className,
  disabled,
  onKeyDown,
  onBlur,
  ...props
}: Omit<ComponentProps<typeof Input>, "value" | "onChange" | "onSelect" | "ref"> & {
  value: string;
  onValueChange: (v: string) => void;
  tokens: readonly Token[];
}) {
  const { t } = useTranslation();
  const listId = useId();
  const wrapper = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  /** Where the caret was last; `null` until the member puts it somewhere. */
  const lastCaret = useRef<number | null>(null);
  /** Open at this caret; `null` when closed. */
  const [caret, setCaret] = useState<number | null>(null);
  /** The `{` whose list the member closed with Escape: typing on leaves it closed. */
  const dismissed = useRef<number | null>(null);
  const [active, setActive] = useState(0);
  /** Where to put the caret once the field shows the inserted token. */
  const [moveTo, setMoveTo] = useState<{ caret: number } | null>(null);
  useLayoutEffect(() => {
    if (moveTo) input.current?.setSelectionRange(moveTo.caret, moveTo.caret);
  }, [moveTo]);

  const open = caret !== null && !disabled;
  const range = open ? (tokenAt(value, caret) ?? { start: caret, end: caret, query: "" }) : null;
  const found = range ? filterTokens(tokens, range.query) : [];
  const current = found[Math.min(active, found.length - 1)];
  const optionId = (name: string) => `${listId}-${name}`;

  const show = (at: number | null) => {
    setCaret(at);
    setActive(0);
  };
  const pick = (name: string) => {
    if (!range) return;
    const next = insertToken(value, range, name);
    lastCaret.current = next.caret;
    onValueChange(next.text);
    setMoveTo({ caret: next.caret });
    show(null);
  };
  const inside = (e: { target: EventTarget | null; preventDefault: () => void }) => {
    if (e.target instanceof Node && wrapper.current?.contains(e.target)) e.preventDefault();
  };

  return (
    <Popover open={open} onOpenChange={(o) => !o && show(null)}>
      <PopoverAnchor asChild>
        <div ref={wrapper} className="relative min-w-0">
          <Input
            {...props}
            ref={input}
            value={value}
            disabled={disabled}
            className={cn(!disabled && "pr-10", className)}
            role="combobox"
            autoComplete="off"
            autoCapitalize="off"
            spellCheck={false}
            aria-autocomplete="list"
            aria-haspopup="listbox"
            aria-expanded={open}
            aria-controls={open ? listId : undefined}
            aria-activedescendant={open && current ? optionId(current.name) : undefined}
            onChange={(e) => {
              const text = e.target.value;
              const at = e.target.selectionStart ?? text.length;
              lastCaret.current = at;
              onValueChange(text);
              const token = tokenAt(text, at);
              if (token?.start !== dismissed.current) dismissed.current = null;
              show(token && dismissed.current === null ? at : null);
            }}
            onSelect={(e) => {
              const at = e.currentTarget.selectionStart;
              lastCaret.current = at;
              // The caret moved with the list open: follow it in the token, else close.
              if (caret !== null && at !== caret)
                show(at !== null && tokenAt(e.currentTarget.value, at) ? at : null);
            }}
            onBlur={(e) => {
              show(null);
              onBlur?.(e);
            }}
            onKeyDown={(e) => {
              // An input method is composing: its keys are not ours.
              if (range && !e.nativeEvent.isComposing) {
                const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
                if (step) {
                  e.preventDefault();
                  if (current)
                    setActive((found.indexOf(current) + step + found.length) % found.length);
                  return;
                }
                if (e.key === "Escape") {
                  e.preventDefault();
                  e.stopPropagation();
                  dismissed.current = tokenAt(value, caret ?? 0)?.start ?? null;
                  show(null);
                  return;
                }
                if (e.key === "Enter" || (e.key === "Tab" && !e.shiftKey && current)) {
                  e.preventDefault();
                  if (current) pick(current.name);
                  return;
                }
              }
              onKeyDown?.(e);
            }}
          />
          {!disabled && (
            <Button
              type="button"
              variant="ghost"
              size="icon"
              data-compact
              className="absolute inset-y-0 right-1 my-auto size-(--control-xs) rounded-full text-muted-foreground"
              aria-label={t("tokens.insert")}
              title={t("tokens.insert")}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => {
                if (open) return show(null);
                const at = Math.min(lastCaret.current ?? value.length, value.length);
                input.current?.focus();
                input.current?.setSelectionRange(at, at);
                dismissed.current = null;
                show(at);
              }}
            >
              <Braces />
            </Button>
          )}
        </div>
      </PopoverAnchor>
      <PopoverContent
        role="presentation"
        align="start"
        collisionPadding={12}
        className="w-(--radix-popover-trigger-width) min-w-64 gap-0 p-2"
        onOpenAutoFocus={(e) => e.preventDefault()}
        onCloseAutoFocus={(e) => e.preventDefault()}
        onInteractOutside={inside}
        // The field handles Escape itself.
        onEscapeKeyDown={(e) => e.preventDefault()}
        onMouseDown={(e) => e.preventDefault()}
      >
        <div id={listId} role="listbox" aria-label={t("tokens.list")}>
          {found.map((x, i) => (
            // biome-ignore lint/a11y/useKeyWithClickEvents: the field handles the keys
            <div
              key={x.name}
              id={optionId(x.name)}
              role="option"
              tabIndex={-1}
              aria-selected={x === current}
              className="flex min-h-(--control-sm) items-center gap-3 rounded-md px-3 py-2 text-sm select-none aria-selected:bg-muted"
              onMouseMove={() => setActive(i)}
              onClick={() => pick(x.name)}
            >
              <span className="font-medium">{`{${x.name}}`}</span>
              <span className="min-w-0 truncate text-muted-foreground">{x.label}</span>
            </div>
          ))}
        </div>
        {found.length === 0 && (
          <p role="status" className="px-2 py-1.5 text-sm text-muted-foreground">
            {t("tokens.none")}
          </p>
        )}
      </PopoverContent>
    </Popover>
  );
}
