import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useCurrentHousehold } from "../hooks/households";
import { keys } from "../hooks/keys";
import { useApi } from "../provider";

export type AppId = Schemas["AppId"];

/** Every app a household can turn on, in navigation order (matches the server's `AppId::ALL`). */
export const APP_IDS: readonly AppId[] = [
  "invoices",
  "subscriptions",
  "budget",
  "accounts",
  "documents",
  "calendar",
  "contacts",
  "shopping",
  "photos",
  "chores",
];

/** Apps that must be on for an app to work. */
export const APP_REQUIRES: Partial<Record<AppId, AppId[]>> = {
  budget: ["accounts"],
};

/** Apps that stop working without `id`. */
export function dependentsOf(id: AppId): AppId[] {
  return APP_IDS.filter((a) => APP_REQUIRES[a]?.includes(id));
}

/**
 * Turn `id` on or off in `enabled`, keeping dependencies whole: turning an app on turns on what it
 * requires, turning one off turns off the apps that need it. Returns the new set in nav order.
 */
export function toggleApp(enabled: readonly AppId[], id: AppId, on: boolean): AppId[] {
  const next = new Set(enabled);
  const visit = (app: AppId) => {
    if (on === next.has(app)) return;
    if (on) next.add(app);
    else next.delete(app);
    for (const other of on ? (APP_REQUIRES[app] ?? []) : dependentsOf(app)) visit(other);
  };
  visit(id);
  return APP_IDS.filter((a) => next.has(a));
}

const NONE: readonly AppId[] = [];

/**
 * The apps the current member can use (the household's apps minus those the owner turned off for
 * them), or none until `/me` has loaded, so nothing of a turned-off app is shown or fetched in the
 * meantime.
 */
export function useEnabledApps(): readonly AppId[] {
  return useCurrentHousehold()?.my_apps ?? NONE;
}

/** The apps turned on for the whole household (Settings → Apps). */
export function useHouseholdApps(): readonly AppId[] {
  return useCurrentHousehold()?.apps ?? NONE;
}

export function useAppEnabled(id: AppId): boolean {
  return useEnabledApps().includes(id);
}

/** Owner only: choose the household's apps. Turned-off apps keep their data. */
export function useSetApps() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (enabled: AppId[]) =>
      unwrap(await api.PUT("/api/households/current/apps", { body: { enabled } })),
    onSuccess: () => qc.invalidateQueries({ queryKey: keys.me }),
  });
}
