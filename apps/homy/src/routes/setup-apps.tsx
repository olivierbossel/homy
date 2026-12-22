import { type AppId, useHouseholdApps, useSetApps } from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import { Loader2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Logo } from "@/components/logo";
import { Button } from "@/components/ui/button";
import { errorMessage } from "@/lib/errors";
import { AppList } from "./settings-apps";

/** First run for a new household's owner: choose the apps, everything preselected. */
export function SetupAppsPage() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const enabled = useHouseholdApps();
  const [apps, setApps] = useState<AppId[]>(() => [...enabled]);
  const save = useSetApps();
  return (
    <div className="grid min-h-dvh place-items-center p-4">
      <div className="panel w-full max-w-xl p-6 sm:p-10">
        <Logo className="mb-8" />
        <h1 className="text-3xl font-light tracking-tight">{t("apps.setup.title")}</h1>
        <p className="mt-2 text-sm text-muted-foreground">{t("apps.setup.hint")}</p>
        <div className="mt-6">
          <AppList value={apps} onChange={setApps} />
        </div>
        <p className="mt-4 text-sm text-muted-foreground">{t("apps.core")}</p>
        <Button
          className="mt-8 h-11 w-full rounded-full"
          disabled={save.isPending}
          onClick={() =>
            save.mutate(apps, {
              onSuccess: () => navigate({ to: "/" }),
              onError: (err) => toast.error(errorMessage(err, t)),
            })
          }
        >
          {save.isPending && <Loader2 className="animate-spin" />}
          {t("apps.setup.continue")}
        </Button>
      </div>
    </div>
  );
}
