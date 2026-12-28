import { rankItems, usePaletteUses } from "@homy/core";
import { Sparkles } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Command,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import { Dialog, DialogContent, DialogDescription, DialogTitle } from "@/components/ui/dialog";
import { MAC } from "@/lib/keys";
import { useAssistant, usePalette } from "@/lib/palette";
import { focusMain } from "../keyboard";
import { type Command as Entry, useCommands } from "./commands";

/** How many commands answer what is typed: more than that is a list to read, not a shortcut. */
const MAX_COMMANDS = 8;
const ASK = "ask";

/** ⌘P or ⌘K (Ctrl elsewhere), without Shift or Alt. */
function opensPalette(e: KeyboardEvent): boolean {
  if (e.shiftKey || e.altKey) return false;
  const key = e.key.toLowerCase();
  if (key === "k") return e.metaKey || e.ctrlKey;
  // On a Mac, Ctrl+P is "previous line" in a text field.
  return key === "p" && (MAC ? e.metaKey : e.ctrlKey);
}

/**
 * The command palette: go anywhere, do what the page does, add something, or ask Homy, from any
 * screen and with the keyboard alone.
 */
export function Palette() {
  const { t } = useTranslation();
  const { open, asking, setOpen } = usePalette();
  // What was picked runs once the palette is gone and focus is back where it was: it may open a
  // window of its own, which must keep the focus it takes.
  const picked = useRef<{ run: () => void; goes?: boolean } | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!opensPalette(e)) return;
      e.preventDefault();
      if (!e.repeat) setOpen(!usePalette.getState().open);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setOpen]);

  return (
    <Dialog open={open} onOpenChange={(o) => setOpen(o)}>
      <DialogContent
        showCloseButton={false}
        className="top-[max(1rem,env(safe-area-inset-top))] translate-y-0 gap-0 overflow-hidden rounded-xl! p-0 sm:top-[18vh] sm:max-w-xl"
        onCloseAutoFocus={(e) => {
          const next = picked.current;
          picked.current = null;
          if (!next) return;
          if (next.goes) {
            e.preventDefault();
            focusMain();
            next.run();
          } else requestAnimationFrame(next.run);
        }}
      >
        <DialogTitle className="sr-only">{t("palette.title")}</DialogTitle>
        <DialogDescription className="sr-only">{t("palette.hint")}</DialogDescription>
        <Body
          asking={asking}
          onPick={(next) => {
            picked.current = next;
            setOpen(false);
          }}
        />
      </DialogContent>
    </Dialog>
  );
}

/** What the palette shows. It lives as long as the palette is open, so each time starts afresh. */
function Body({
  asking,
  onPick,
}: {
  asking: boolean;
  onPick: (next: { run: () => void; goes?: boolean }) => void;
}) {
  const { t } = useTranslation();
  const ask = useAssistant((a) => a.ask);
  const commands = useCommands();
  const { uses, used } = usePaletteUses();
  const [query, setQuery] = useState("");
  const q = query.trim();

  const pick = (c: Entry) => {
    used(c.id);
    onPick(c);
  };
  const row = (c: Entry) => (
    <CommandItem
      key={c.id}
      value={c.id}
      data-checked={c.checked || undefined}
      onSelect={() => pick(c)}
    >
      <c.icon />
      <span className="truncate">{c.label}</span>
      {c.hint && <span className="truncate text-xs text-muted-foreground">{c.hint}</span>}
    </CommandItem>
  );
  const of = (start: Entry["start"]) => commands.filter((c) => c.start === start);
  const found = q ? rankItems(commands, q, uses).slice(0, MAX_COMMANDS) : [];
  const groups = q
    ? [{ id: "commands", heading: t("palette.commands"), rows: found }]
    : [
        { id: "page", heading: t("palette.onThisPage"), rows: of("page") },
        { id: "place", heading: t("keyboard.goTo"), rows: of("place") },
        { id: "create", heading: t("palette.new"), rows: of("create") },
      ];
  const askFirst = asking || q.endsWith("?");
  const askRow = (
    <CommandGroup key={ASK}>
      <CommandItem value={ASK} onSelect={() => onPick({ run: () => ask(q) })}>
        <Sparkles className="text-brand" />
        <span className="truncate">{q ? t("assistant.askThis", { q }) : t("assistant.title")}</span>
      </CommandItem>
    </CommandGroup>
  );

  return (
    <Command shouldFilter={false} loop>
      <CommandInput
        placeholder={t(asking ? "ask.placeholder" : "palette.placeholder")}
        aria-label={t(asking ? "ask.placeholder" : "palette.placeholder")}
        value={query}
        onValueChange={setQuery}
      />
      <CommandList className="max-h-[min(26rem,55dvh)]">
        {askFirst && askRow}
        {groups.map(
          (g) =>
            g.rows.length > 0 && (
              <CommandGroup key={g.id} heading={g.heading}>
                {g.rows.map(row)}
              </CommandGroup>
            ),
        )}
        {!askFirst && askRow}
      </CommandList>
    </Command>
  );
}
