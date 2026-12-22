import { useLogout, useMyHouseholds, useSession, useSwitchHousehold } from "@homy/core";
import { DoorClosed, LogOut } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Logo } from "@/components/logo";
import { Button } from "@/components/ui/button";

/** Shown when the server refuses this member the household, e.g. a guest past their last day. */
export function AccessEnded({ message }: { message: string }) {
  const { t } = useTranslation();
  const logout = useLogout();
  const guest = message.includes("guest access ended");
  const hid = useSession((s) => s.householdId);
  const switchTo = useSwitchHousehold();
  // Without a stored choice, the server already fell back to the best one: none is left.
  const others = (useMyHouseholds(!!hid).data ?? []).filter((h) => h.id !== hid);
  return (
    <main className="grid min-h-dvh place-items-center p-6">
      <div className="panel grid w-full max-w-md gap-5 p-8 text-center">
        <div className="mx-auto">
          <Logo />
        </div>
        <span className="tile mx-auto size-12" style={{ background: "var(--tile-calendar)" }}>
          <DoorClosed className="size-5" />
        </span>
        <div className="grid gap-2">
          <h1 className="text-2xl font-light tracking-tight text-balance">
            {guest ? t("guest.ended") : t("guest.noAccess")}
          </h1>
          <p className="text-muted-foreground">{t("guest.endedHint")}</p>
        </div>
        {hid && others.length > 0 && (
          <section className="grid gap-2 text-left" aria-label={t("households.others")}>
            <h2 className="text-sm font-medium text-muted-foreground">{t("households.others")}</h2>
            {others.map((h) => (
              <Button
                key={h.id}
                variant="secondary"
                className="h-11 justify-between rounded-xl"
                onClick={() => switchTo(h.id)}
              >
                <span className="truncate">{h.name}</span>
                <span className="text-xs text-muted-foreground">{t("households.open")}</span>
              </Button>
            ))}
          </section>
        )}
        <Button
          variant="outline"
          className="mx-auto h-11 rounded-full px-5"
          onClick={() => logout.mutate()}
        >
          <LogOut /> {t("auth.signOut")}
        </Button>
      </div>
    </main>
  );
}
