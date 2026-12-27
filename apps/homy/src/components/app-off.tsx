import { type AppId, useAppEnabled, useCurrentHousehold } from "@homy/core";
import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { appManifests } from "@/apps";
import { tileStyle } from "@/lib/modules";

/** Renders an app's page, or says it is turned off when the household has it off. */
export function AppRoute({ id }: { id: AppId }) {
  const known = useCurrentHousehold() !== undefined;
  const on = useAppEnabled(id);
  const m = appManifests[id];
  if (!known) return null;
  return on ? <m.Page /> : <AppOff id={id} />;
}

function AppOff({ id }: { id: AppId }) {
  const { t } = useTranslation();
  const owner = useCurrentHousehold()?.role === "owner";
  const m = appManifests[id];
  return (
    <section className="panel mx-auto mt-10 grid max-w-md justify-items-start gap-4 p-8">
      <span className="tile size-12" style={tileStyle(id)}>
        <m.icon className="size-5" strokeWidth={1.75} />
      </span>
      <h1 className="text-2xl font-light tracking-tight">
        {t("apps.off.title", { app: t(`nav.${id}`) })}
      </h1>
      <p className="text-muted-foreground">{t(owner ? "apps.off.owner" : "apps.off.member")}</p>
      {owner && (
        <Link
          to="/household/$section"
          params={{ section: "apps" }}
          className="inline-flex h-(--control-sm) items-center rounded-full bg-primary px-5 text-sm font-medium text-primary-foreground transition hover:opacity-90"
        >
          {t("apps.off.openSettings")}
        </Link>
      )}
    </section>
  );
}
