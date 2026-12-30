import { type ExternalApp, useExternalApps } from "@homy/core";
import { AppWindow, Gauge, type LucideIcon } from "lucide-react";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import type { ModuleDef } from "@/lib/modules";

/** The icons a package can name. */
const ICONS: Record<string, LucideIcon> = { gauge: Gauge };

export const externalIcon = (app: ExternalApp): LucideIcon => ICONS[app.manifest.icon] ?? AppWindow;

/** A package's own words, in the member's language. */
export const words = (w: ExternalApp["manifest"]["name"], language: string) =>
  (language.startsWith("fr") && w.fr) || w.en;

export const externalPath = (id: string) => `/x/${id}`;

/** What the assistant used, when it is a tool of an external app: the app's name. */
export function useToolApp() {
  const { data } = useExternalApps();
  const { i18n } = useTranslation();
  return (tool: string) => {
    const app = data?.find((a) => tool.startsWith(`ext_${a.manifest.id.replace(".", "-")}__`));
    return app && words(app.manifest.name, i18n.language);
  };
}

/** The external apps this member has, as places of the navigation. */
export function useExternalModules(): ModuleDef[] {
  const { data } = useExternalApps();
  const { i18n } = useTranslation();
  return useMemo(
    () =>
      (data ?? [])
        .filter((a) => a.mine)
        .map((a) => {
          const { id, name } = a.manifest;
          // Places are named by `nav.<id>`: a package brings its own words.
          i18n.addResource("en", "translation", `nav.${id}`, name.en, { silent: true });
          if (name.fr)
            i18n.addResource("fr", "translation", `nav.${id}`, name.fr, { silent: true });
          return { id, path: externalPath(id), icon: externalIcon(a), key: "" };
        }),
    [data, i18n],
  );
}
