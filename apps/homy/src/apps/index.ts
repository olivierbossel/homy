import { APP_IDS, type AppId, useEnabledApps, useIsGuest } from "@homy/core";
import { useMemo } from "react";
import { type AppManifest, coreModules, type ModuleDef } from "@/lib/modules";
import { manifest as accounts } from "./accounts/manifest";
import { manifest as budget } from "./budget/manifest";
import { manifest as calendar } from "./calendar/manifest";
import { manifest as chores } from "./chores/manifest";
import { manifest as contacts } from "./contacts/manifest";
import { manifest as documents } from "./documents/manifest";
import { manifest as invoices } from "./invoices/manifest";
import { manifest as photos } from "./photos/manifest";
import { manifest as shopping } from "./shopping/manifest";
import { manifest as subscriptions } from "./subscriptions/manifest";

/** Every app, keyed by id. */
export const appManifests: Record<AppId, AppManifest> = {
  invoices,
  subscriptions,
  budget,
  accounts,
  documents,
  calendar,
  contacts,
  shopping,
  photos,
  chores,
};

/** All apps in navigation order, on or off. */
export const allApps: AppManifest[] = APP_IDS.map((id) => appManifests[id]);

/** The apps turned on for the current household, in navigation order. */
export function useApps(): AppManifest[] {
  const enabled = useEnabledApps();
  return useMemo(() => allApps.filter((a) => enabled.includes(a.id)), [enabled]);
}

/** Today, the Inbox and Files; guests have neither the Inbox nor Files. */
export function useCoreModules(): ModuleDef[] {
  const guest = useIsGuest();
  return useMemo(
    () => (guest ? coreModules.filter((m) => m.id !== "inbox" && m.id !== "files") : coreModules),
    [guest],
  );
}

/** The navigation: core modules, then the apps that are on. */
export function useModules(): ModuleDef[] {
  const apps = useApps();
  const core = useCoreModules();
  return useMemo(() => [...core, ...apps], [core, apps]);
}
