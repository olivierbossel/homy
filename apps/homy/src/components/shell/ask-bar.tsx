import { useNavigate } from "@tanstack/react-router";
import { House, Settings, Sparkles } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useModules } from "@/apps";
import {
  Command,
  CommandDialog,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import { useAssistant, usePalette } from "@/lib/palette";
import { AssistantSheet } from "./assistant";

/** Floating "Ask Homy" bar (desktop) + ⌘K palette (all sizes; the mobile dock opens it too). */
export function AskBar() {
  const { t } = useTranslation();
  const { open, setOpen } = usePalette();
  const navigate = useNavigate();
  const ask = useAssistant((a) => a.ask);
  const [query, setQuery] = useState("");
  const modules = useModules();

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() === "k" && (e.metaKey || e.ctrlKey)) {
        e.preventDefault();
        setOpen(!usePalette.getState().open);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setOpen]);

  const askHomy = (q?: string) => {
    setOpen(false);
    setQuery("");
    ask(q);
  };

  const go = (to: string) => {
    setOpen(false);
    void navigate({ to });
  };

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="panel-floating fixed bottom-6 left-1/2 z-30 hidden h-13 w-[min(34rem,calc(100%-1.5rem))] -translate-x-1/2 items-center gap-3 rounded-full px-6 text-left text-sm text-muted-foreground transition hover:text-foreground lg:left-[calc(50%+9.25rem)] lg:flex"
      >
        <Sparkles className="size-5 text-brand" />
        <span className="flex-1">{t("ask.placeholder")}</span>
        <kbd className="hidden rounded-md bg-accent px-1.5 py-0.5 font-sans text-xs sm:inline">
          {t("ask.shortcut")}
        </kbd>
      </button>
      <CommandDialog
        open={open}
        onOpenChange={(o) => {
          setOpen(o);
          if (!o) setQuery("");
        }}
        title={t("nav.assistant")}
      >
        <Command>
          <CommandInput placeholder={t("ask.placeholder")} value={query} onValueChange={setQuery} />
          <CommandList>
            <CommandGroup forceMount>
              <CommandItem forceMount value="__ask" onSelect={() => askHomy(query)}>
                <Sparkles className="text-brand" />
                {query.trim() ? t("assistant.askThis", { q: query.trim() }) : t("assistant.title")}
              </CommandItem>
            </CommandGroup>
            <CommandGroup heading="Homy">
              {modules.map((m) => (
                <CommandItem key={m.id} onSelect={() => go(m.path)}>
                  <m.icon /> {t(`nav.${m.id}`)}
                </CommandItem>
              ))}
              <CommandItem onSelect={() => go("/household")}>
                <House /> {t("nav.householdSettings")}
              </CommandItem>
              <CommandItem onSelect={() => go("/settings")}>
                <Settings /> {t("nav.settings")}
              </CommandItem>
            </CommandGroup>
          </CommandList>
        </Command>
      </CommandDialog>
      <AssistantSheet />
    </>
  );
}
