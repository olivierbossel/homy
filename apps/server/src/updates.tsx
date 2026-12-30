import { Download, ExternalLink, Loader2, RefreshCw } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { native, type Update } from "./native";

const RELEASES = "https://github.com/olivierbossel/homy/releases/latest";

/** The update as the app knows it; null while it isn't known, or in a build without updates. */
export function useUpdate(): Update | null {
  const [update, setUpdate] = useState<Update | null>(null);
  useEffect(() => {
    const stop = native.onUpdate(setUpdate);
    // News may come before the first answer, and is more recent.
    void native.updateState().then((u) => setUpdate((now) => now ?? u));
    return stop;
  }, []);
  return update?.on ? update : null;
}

/** A new version, and the button that installs it. */
export function UpdatePanel({ update, busy }: { update: Update; busy: boolean }) {
  const { t } = useTranslation();
  if (!update.version) return null;
  const { installing, in_place } = update;
  return (
    <section className="panel moves grid gap-4 p-6 sm:p-8">
      <div role="status" className="grid gap-1">
        <h2 className="text-base font-medium">
          {t(installing ? "serverApp.updating" : "serverApp.updateReady", {
            version: update.version,
          })}
        </h2>
        <p className="text-sm text-muted-foreground">
          {t(in_place ? "serverApp.updateHint" : "serverApp.updateByHand")}
        </p>
        {update.error && (
          <p className="text-sm break-words">
            {t("serverApp.updateFailed", { message: update.error })}
          </p>
        )}
      </div>
      {in_place ? (
        <Button
          className="justify-self-start"
          disabled={installing || busy}
          // What goes wrong comes back in the update's own state.
          onClick={() => void native.installUpdate().catch(() => {})}
        >
          {installing ? (
            <Loader2 className="animate-spin motion-reduce:animate-none" />
          ) : (
            <Download />
          )}
          {t("serverApp.install")}
        </Button>
      ) : (
        <Button className="justify-self-start" onClick={() => void native.open(RELEASES)}>
          <ExternalLink />
          {t("serverApp.download")}
        </Button>
      )}
    </section>
  );
}

/** The version, and looking for a newer one. */
export function VersionLine({ update }: { update: Update }) {
  const { t } = useTranslation();
  const [asked, setAsked] = useState<"no" | "asking" | "current" | "failed">("no");
  const check = async () => {
    setAsked("asking");
    try {
      const now = await native.checkUpdate();
      setAsked(now.version ? "no" : "current");
    } catch {
      setAsked("failed");
    }
  };
  return (
    <footer className="flex flex-wrap items-center justify-between gap-3 px-2 text-sm text-muted-foreground">
      <p role="status">
        {`Homy ${update.current}`}
        {asked === "current" && ` · ${t("serverApp.upToDate")}`}
        {asked === "failed" && ` · ${t("serverApp.checkFailed")}`}
      </p>
      <Button variant="ghost" disabled={asked === "asking" || update.installing} onClick={check}>
        <RefreshCw
          className={asked === "asking" ? "animate-spin motion-reduce:animate-none" : undefined}
        />
        {t("serverApp.checkUpdates")}
      </Button>
    </footer>
  );
}
