import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { FirstSteps } from "./first-steps";
import { Home } from "./home";
import { native, type Setup, type Status } from "./native";

type T = ReturnType<typeof useTranslation>["t"];

/** Does it, and says what went wrong when it does. True when it worked. */
export async function attempt(t: T, work: () => Promise<unknown>): Promise<boolean> {
  try {
    await work();
    return true;
  } catch (e) {
    toast.error(t("serverApp.problem", { message: String(e) }));
    return false;
  }
}

export function App() {
  const { t, i18n } = useTranslation();
  const [setup, setSetup] = useState<Setup | null>(null);
  const [status, setStatus] = useState<Status | null>(null);

  const reload = useCallback(async () => setSetup(await native.setup()), []);
  useEffect(() => {
    // News may come before the first answer, and is more recent.
    const stop = native.onNews((news) => {
      if (news.kind === "status") setStatus(news);
      else if (news.error)
        toast.error(t("serverApp.backupFailed", { message: news.error }), { id: "backup" });
      else toast.success(t("serverApp.backupDone", { file: news.file }), { id: "backup" });
    });
    void native.status().then((s) => setStatus((now) => now ?? s));
    void reload();
    return stop;
  }, [reload, t]);

  // The icon's menu speaks the window's language.
  useEffect(() => {
    if (!i18n.language) return;
    const words = [
      "running",
      "stopped",
      "starting",
      "stopping",
      "restarting",
      "failed",
      "open",
      "start",
      "stop",
    ];
    void native.trayWords({
      ...Object.fromEntries(words.map((w) => [w, t(`serverApp.${w}`)])),
      show: t("serverApp.trayShow"),
      quit: t("serverApp.trayQuit"),
      update: t("serverApp.trayUpdate"),
    });
  }, [t, i18n.language]);

  if (!setup || !status) return null;
  if (!setup.options && !setup.error) return <FirstSteps setup={setup} onDone={reload} />;
  return <Home setup={setup} status={status} onSaved={reload} />;
}
