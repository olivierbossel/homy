import { type Schemas, unwrap } from "@homy/api-client";
import { useQuery } from "@tanstack/react-query";
import { useMe } from "./hooks/households";
import { keys } from "./hooks/keys";
import { usePreferences } from "./hooks/members";
import { useApi, useSession } from "./provider";

/** Where an item lives: the member's own space, or the Family space everyone shares. */
export type Space = Schemas["Space"];
/** What a list shows: everything visible, my own space, or the Family space. */
export type SpaceFilter = "all" | "mine" | "family";
export const SPACE_FILTERS: readonly SpaceFilter[] = ["all", "mine", "family"];

export type SpaceStorage = Schemas["SpaceStorage"];

/** The space new items go to unless the member picks another (Family when unset). */
export function useDefaultSpace(): Space {
  return usePreferences()?.default_space === "mine" ? "mine" : "family";
}

/**
 * Who an item belongs to, from the viewer's side: `family` (shared), `mine`, or `other` (a
 * supervised child's private item).
 */
export function useOwnership() {
  const me = useMe().data?.user.id;
  return (ownerId: string | null | undefined): "family" | "mine" | "other" =>
    ownerId == null ? "family" : ownerId === me ? "mine" : "other";
}

/** Keep the items a filter shows (for endpoints that return every visible item). */
export function inSpace<T extends { owner_id?: string | null }>(
  items: T[],
  filter: SpaceFilter,
  me: string | undefined,
): T[] {
  if (filter === "all") return items;
  if (filter === "family") return items.filter((i) => i.owner_id == null);
  return items.filter((i) => i.owner_id != null && i.owner_id === me);
}

/** Owner only: how full the Family space and each member's space are (sizes only). */
export function useHouseholdStorage(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.storage(hid),
    enabled,
    queryFn: async () => unwrap(await api.GET("/api/households/current/storage")),
  });
}
