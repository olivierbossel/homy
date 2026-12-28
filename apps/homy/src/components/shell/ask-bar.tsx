import { Sparkles } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Kbd, KbdGroup } from "@/components/ui/kbd";
import { MOD } from "@/lib/keys";
import { usePalette } from "@/lib/palette";
import { AssistantSheet } from "./assistant";
import { Palette } from "./palette";

/** The floating "Ask Homy" bar (desktop), and what it opens: the palette and the assistant. */
export function AskBar() {
  const { t } = useTranslation();
  const setOpen = usePalette((s) => s.setOpen);
  return (
    <>
      <button
        type="button"
        data-shell-nav
        onClick={() => setOpen(true, true)}
        className="panel-floating fixed bottom-[max(1.5rem,calc(env(safe-area-inset-bottom)+0.5rem))] left-1/2 z-30 hidden h-13 w-[min(34rem,calc(100%-1.5rem))] -translate-x-1/2 items-center gap-3 rounded-full px-6 text-left text-sm text-muted-foreground transition hover:text-foreground lg:left-[calc(50%+9.25rem)] lg:flex"
      >
        <Sparkles className="size-5 text-brand" />
        <span className="flex-1">{t("ask.placeholder")}</span>
        <KbdGroup aria-hidden>
          <Kbd>{MOD}</Kbd>
          <Kbd>K</Kbd>
        </KbdGroup>
      </button>
      <Palette />
      <AssistantSheet />
    </>
  );
}
