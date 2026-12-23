import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback } from "react";
import { create } from "zustand";
import { useMe } from "./hooks/households";
import { keys } from "./hooks/keys";
import { usePreferences } from "./hooks/members";
import { useApi, useSession } from "./provider";

/** Where an item goes: `mine`, `family`, or a space's id (a shared space). */
export type Space = Schemas["Space"];
/** What a list shows: everything visible, my own space, the Family space, or one space by id. */
export type SpaceFilter = "all" | "mine" | "family" | (string & {});
export const SPACE_FILTERS: readonly SpaceFilter[] = ["all", "mine", "family"];

export type SpaceStorage = Schemas["SpaceStorage"];
export type SpaceInfo = Schemas["SpaceInfo"];
export type FormerSpace = Schemas["FormerSpace"];
/** Who sees an item, from the viewer's side. */
export type Ownership = "family" | "mine" | "shared" | "other";

/** The space new items go to unless the member picks another (Family when unset). */
export function useDefaultSpace(): Space {
  return usePreferences()?.default_space === "mine" ? "mine" : "family";
}

/** The spaces the member sees: Family, their own, their shared spaces, and supervised children's. */
export function useSpaces() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.spaces(hid),
    enabled: !!hid,
    staleTime: 60_000,
    queryFn: async () => unwrap(await api.GET("/api/spaces")),
  });
}

/** Look a space up by id: what it is to the viewer and its details. */
export function useSpaceOf() {
  const me = useMe().data?.user.id;
  const spaces = useSpaces().data;
  return useCallback(
    (spaceId: string | null | undefined): { ownership: Ownership; space?: SpaceInfo } => {
      const space = spaces?.find((s) => s.id === spaceId);
      if (!space || space.kind === "family") return { ownership: "family", space };
      if (space.kind === "shared") return { ownership: "shared", space };
      return { ownership: space.owner_user_id === me ? "mine" : "other", space };
    },
    [spaces, me],
  );
}

/**
 * Who sees an item: `family` (everyone), `mine`, `shared` (a shared space), or `other` (a
 * supervised child's private item).
 */
export function useOwnership() {
  const of = useSpaceOf();
  return useCallback(
    (spaceId: string | null | undefined): Ownership => of(spaceId).ownership,
    [of],
  );
}

/** A space id as forms name it: `mine`, `family`, or the id of a shared space. */
export function useSpaceWord() {
  const of = useSpaceOf();
  return useCallback(
    (spaceId: string | null | undefined): Space => {
      const { ownership } = of(spaceId);
      if (ownership === "family") return "family";
      if (ownership === "mine") return "mine";
      return spaceId ?? "family";
    },
    [of],
  );
}

/** Keep the items a filter shows (for endpoints that return every visible item). */
export function inSpace<T extends { space_id: string }>(
  items: T[],
  filter: SpaceFilter,
  ownership: (spaceId: string) => Ownership,
): T[] {
  if (filter === "all") return items;
  if (filter === "family" || filter === "mine")
    return items.filter((i) => ownership(i.space_id) === filter);
  return items.filter((i) => i.space_id === filter);
}

/** After a move or a change of members, every list may show different items. */
function useSpacesMutation<A, R>(fn: (api: ReturnType<typeof useApi>, arg: A) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (arg: A) => fn(api, arg),
    onSettled: () => qc.invalidateQueries(),
  });
}

/** The space for exactly these members (the caller is always in), created on first use. */
export function useSpaceFor() {
  return useSpacesMutation(async (api, members: string[]) =>
    unwrap(await api.POST("/api/spaces/for", { body: { members } })),
  );
}

/** Move an item to another space. */
export function useShareItem() {
  return useSpacesMutation(async (api, body: Schemas["ShareItem"]) =>
    unwrap(await api.POST("/api/spaces/share", { body })),
  );
}

export function useRenameSpace() {
  return useSpacesMutation(async (api, { id, name }: { id: string; name: string }) =>
    unwrap(await api.PATCH("/api/spaces/{id}", { params: { path: { id } }, body: { name } })),
  );
}

export function useDeleteSpace() {
  return useSpacesMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/spaces/{id}", { params: { path: { id } } })),
  );
}

/** Add a member to a shared space, or change their role (`edit` or `read`). */
export function useSetSpaceMember() {
  return useSpacesMutation(
    async (api, { id, userId, role }: { id: string; userId: string; role: "edit" | "read" }) =>
      unwrap(
        await api.PUT("/api/spaces/{id}/members/{user_id}", {
          params: { path: { id, user_id: userId } },
          body: { role },
        }),
      ),
  );
}

/** Take a member out of a shared space (a member may always leave). */
export function useRemoveSpaceMember() {
  return useSpacesMutation(async (api, { id, userId }: { id: string; userId: string }) =>
    unwrap(
      await api.DELETE("/api/spaces/{id}/members/{user_id}", {
        params: { path: { id, user_id: userId } },
      }),
    ),
  );
}

/** Owner only: what members who left kept in their own space. */
export function useFormerSpaces(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.formerSpaces(hid),
    enabled: enabled && !!hid,
    queryFn: async () => unwrap(await api.GET("/api/households/current/former-spaces")),
  });
}

/** Owner only: move what a former member left to Family. */
export function useAdoptFormerSpace() {
  return useSpacesMutation(async (api, id: string) =>
    unwrap(
      await api.POST("/api/households/current/former-spaces/{id}/family", {
        params: { path: { id } },
      }),
    ),
  );
}

/** Owner only: delete what a former member left. */
export function usePurgeFormerSpace() {
  return useSpacesMutation(async (api, id: string) =>
    unwrap(
      await api.DELETE("/api/households/current/former-spaces/{id}", { params: { path: { id } } }),
    ),
  );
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

/** Create a named shared space up front ("Parents"); the caller is always in it, with `edit`. */
export function useCreateSpace() {
  return useSpacesMutation(async (api, body: Schemas["NewSpace"]) =>
    unwrap(await api.POST("/api/spaces", { body })),
  );
}

const viewSpaces = create<{ byHousehold: Record<string, Space> }>(() => ({ byHousehold: {} }));

/**
 * The one space a scoped view shows (a budget, net worth, the month review): what the member
 * picked last in this household, else their default space. Every scoped view shares it, so the
 * Money pages stay on the same space.
 */
export function useViewSpace(): [Space, (space: Space) => void] {
  const hid = useSession((s) => s.householdId) ?? "";
  const fallback = useDefaultSpace();
  const picked = viewSpaces((s) => s.byHousehold[hid]);
  const spaces = useSpaces().data;
  // A shared space the member left or deleted falls back to the default.
  const gone =
    !!picked &&
    !!spaces &&
    picked !== "mine" &&
    picked !== "family" &&
    !spaces.some((sp) => sp.id === picked);
  const space = picked && !gone ? picked : fallback;
  const set = useCallback(
    (next: Space) =>
      viewSpaces.setState((s) => ({ byHousehold: { ...s.byHousehold, [hid]: next } })),
    [hid],
  );
  return [space, set];
}

/** Whether the member may change things in `space` (`edit` role; their own and Family always). */
export function useCanEditSpace(space: Space): boolean {
  const spaces = useSpaces().data;
  if (space === "mine" || space === "family") return true;
  return spaces?.find((s) => s.id === space)?.role === "edit";
}
