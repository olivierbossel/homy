import { APP_IDS, type AppId, useEnabledApps, useIsGuest } from "@homy/core";
import { useMemo } from "react";
import { useExternalModules } from "@/external";
import { type AppManifest, coreModules, type ModuleDef } from "@/lib/modules";
import { manifest as calendar } from "./calendar/manifest";
import { manifest as chores } from "./chores/manifest";
import { manifest as contacts } from "./contacts/manifest";
import { manifest as documents } from "./documents/manifest";
import { manifest as money } from "./money/manifest";
import { manifest as photos } from "./photos/manifest";
import { manifest as rewards } from "./rewards/manifest";
import { manifest as shopping } from "./shopping/manifest";
import { manifest as todo } from "./todo/manifest";

/** Every app, keyed by id. */
export const appManifests: Record<AppId, AppManifest> = {
  money,
  documents,
  calendar,
  contacts,
  shopping,
  todo,
  photos,
  chores,
  rewards,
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

/** The navigation: core modules, the apps that are on, then the external ones. */
export function useModules(): ModuleDef[] {
  const apps = useApps();
  const core = useCoreModules();
  const external = useExternalModules();
  return useMemo(() => [...core, ...apps, ...external], [core, apps, external]);
}
