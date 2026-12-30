import {
  type ExternalApp,
  useAllowExternal,
  useCurrentHousehold,
  useExternalApps,
  useMe,
} from "@homy/core";
import { useParams } from "@tanstack/react-router";
import { SlidersHorizontal } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { PageHeader } from "@/components/page-bar";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { errorMessage } from "@/lib/errors";
import { words } from ".";
import { ExternalFrame } from "./frame";
import { Permissions } from "./permissions";
import { Manage } from "./settings";

/** An app that isn't part of Homy. Homy draws the header, so that the app can't pretend to be it. */
export function ExternalPage() {
  const { app: id } = useParams({ strict: false }) as { app: string };
  const { t, i18n } = useTranslation();
  const { data } = useExternalApps();
  const owner = useCurrentHousehold()?.role === "owner";
  const [managing, setManaging] = useState(false);
  const app = data?.find((a) => a.manifest.id === id);
  if (!data) return null;
  if (!app?.mine)
    return (
      <section className="panel mx-auto mt-10 grid max-w-md gap-4 p-8">
        <h1 className="text-2xl font-light tracking-tight">{t("external.offTitle")}</h1>
        <p className="text-muted-foreground">{t("external.off")}</p>
      </section>
    );
  const name = words(app.manifest.name, i18n.language);
  const unanswered = app.granted.length > 0 && !app.allowed;
  return (
    // Another app starts from nothing.
    <div key={id} className="grid gap-4">
      <PageHeader
        title={name}
        subtitle={<p className="mt-1 text-muted-foreground">{t("external.badge")}</p>}
        actions={[
          {
            label: t("external.manage"),
            icon: SlidersHorizontal,
            onSelect: () => setManaging(true),
          },
        ]}
      />
      {unanswered ? <Ask app={app} name={name} /> : <ExternalFrame app={app} name={name} />}
      <Dialog open={managing} onOpenChange={setManaging}>
        <DialogContent size="md">
          <Manage app={app} owner={owner} onClose={() => setManaging(false)} />
        </DialogContent>
      </Dialog>
    </div>
  );
}

/** The first time: may this app use my own data? It opens either way. */
function Ask({ app, name }: { app: ExternalApp; name: string }) {
  const { t } = useTranslation();
  const me = useMe().data;
  const allow = useAllowExternal();
  if (!me) return null;
  // The household's owner answers for a child, in the settings.
  if (me.policy?.profile === "child") return <ExternalFrame app={app} name={name} />;
  const answer = (permissions: string[]) =>
    allow.mutate(
      { app: app.manifest.id, userId: me.user.id, permissions },
      { onError: (e) => toast.error(errorMessage(e, t)) },
    );
  return (
    <section className="panel grid max-w-xl gap-5 p-(--panel-pad)">
      <h2 className="text-lg font-medium">{t("external.ask.title", { app: name })}</h2>
      <Permissions of={app.granted} />
      <p className="text-sm text-muted-foreground">{t("external.ask.hint")}</p>
      <div className="flex flex-wrap gap-2">
        <Button disabled={allow.isPending} onClick={() => answer(app.granted)}>
          {t("external.ask.allow")}
        </Button>
        <Button variant="outline" disabled={allow.isPending} onClick={() => answer([])}>
          {t("external.ask.refuse")}
        </Button>
      </div>
    </section>
  );
}
