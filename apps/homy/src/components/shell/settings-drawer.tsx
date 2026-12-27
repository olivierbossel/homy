import { resolveSettingsSection, useCurrentHousehold } from "@homy/core";
import { useRef } from "react";
import { useTranslation } from "react-i18next";
import { Sheet, SheetContent, SheetTitle } from "@/components/ui/sheet";
import { useUserSettings } from "@/lib/user-settings";
import { SettingsSection } from "@/routes/settings";
import { CORE, useSettingsContext } from "@/routes/settings-sections";
import { InDrawer } from "@/routes/settings-ui";
import { focusMain } from "./keyboard";

/**
 * My settings, opened from an app: a drawer on the right, with the app in full view beside it so
 * the member sees what each setting changes.
 */
export function SettingsDrawer() {
  const { t } = useTranslation();
  const ctx = useSettingsContext();
  const household = useCurrentHousehold();
  const { section, close } = useUserSettings();
  // The section stays while the drawer slides out.
  const last = useRef(section);
  if (section) last.current = section;
  const opener = useRef<HTMLElement | null>(null);
  if (!household) return null;
  // A section the member doesn't have (a guest's accounts) falls back like its page does.
  const shown = last.current ? resolveSettingsSection("you", last.current, ctx) : null;
  const label = shown ? t(CORE.you[shown]?.label ?? `nav.${shown}`) : "";
  return (
    <Sheet open={!!section} onOpenChange={(o) => !o && close()}>
      <SheetContent
        aria-describedby={undefined}
        overlayClassName="bg-transparent supports-backdrop-filter:backdrop-blur-none"
        className="w-full gap-0 data-[side=right]:w-full data-[side=right]:sm:max-w-md"
        onOpenAutoFocus={() => {
          const el = document.activeElement as HTMLElement | null;
          // Opened from a menu, which closes: focus goes back to the button of that menu.
          const button = el?.closest("[role=menu]")?.getAttribute("aria-labelledby");
          opener.current = button ? document.getElementById(button) : el;
        }}
        onCloseAutoFocus={(e) => {
          e.preventDefault();
          const el = opener.current;
          if (el?.isConnected && el !== document.body) el.focus({ preventScroll: true });
          else focusMain();
        }}
      >
        <SheetTitle className="sr-only">{`${t("settings.title")} · ${label}`}</SheetTitle>
        <div className="min-h-0 flex-1 overflow-y-auto p-6 pt-[max(1.5rem,env(safe-area-inset-top))] pb-[max(1.5rem,env(safe-area-inset-bottom))]">
          <InDrawer value={true}>
            {shown && <SettingsSection group="you" section={shown} />}
          </InDrawer>
        </div>
      </SheetContent>
    </Sheet>
  );
}
