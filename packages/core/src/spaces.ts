import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useMemo } from "react";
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

/** The icons a space may have, as the server names them. */
export const SPACE_ICONS = [
  "users",
  "group",
  "lock",
  "home",
  "heart",
  "gift",
  "baby",
  "plane",
  "briefcase",
  "paw",
  "book",
  "star",
] as const;
export type SpaceIconName = (typeof SPACE_ICONS)[number];

/** The icons to choose from: without two old defaults that look like Family's or like each other. */
export const SPACE_ICON_CHOICES = SPACE_ICONS.filter((i) => i !== "group" && i !== "lock");

/** The icons given to new spaces, in the server's order; `users` stays Family's. */
const FREE_ICONS: readonly SpaceIconName[] = [
  "heart",
  "star",
  "home",
  "book",
  "gift",
  "plane",
  "briefcase",
  "paw",
  "baby",
];

/** A space's icon, with a sensible one for a name this app doesn't know yet. */
export function iconOf(space: Pick<SpaceInfo, "kind" | "icon"> | undefined): SpaceIconName {
  const known = SPACE_ICONS.find((i) => i === space?.icon);
  return known ?? ((space?.kind ?? "family") === "family" ? "users" : "star");
}

/** The icon the fewest of `spaces` have: what a new space starts on. */
export function leastUsedIcon(spaces: Pick<SpaceInfo, "icon">[]): SpaceIconName {
  const count = (icon: SpaceIconName) => spaces.filter((s) => s.icon === icon).length;
  return FREE_ICONS.reduce(
    (best, i) => (count(i) < count(best) ? i : best),
    FREE_ICONS[0] ?? "star",
  );
}

/** Whether the member chooses the space's icon, which everyone then sees. Their own space shows none. */
export function useCanStyleSpace(): (space: SpaceInfo) => boolean {
  const me = useMe().data;
  return (space) => {
    if (space.kind === "family") return me?.role === "owner" || me?.role === "admin";
    if (space.kind === "personal") return false;
    return space.role === "edit";
  };
}

/** The space the member chose for new items in their preferences, if they did. */
function useChosenSpace(): Space | null {
  const chosen = usePreferences()?.default_space;
  return chosen === "mine" || chosen === "family" ? chosen : null;
}

/**
 * The space new items go to unless the member picks another: the one they chose in their
 * preferences, else their own, whichever spaces they selected. Sharing is always a choice: nothing
 * defaults to Family.
 */
export function useDefaultSpace(): Space {
  return useChosenSpace() ?? "mine";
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

/** The space behind what forms name `mine`, `family` or an id. */
export function useSpaceByWord(): (space: Space) => SpaceInfo | undefined {
  const spaces = useSpaces().data;
  const of = useSpaceOf();
  return useCallback(
    (word) => spaces?.find((s) => s.id === word || of(s.id).ownership === word),
    [spaces, of],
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

/** Rename a shared space, or change a space's color and icon. */
export function useUpdateSpace() {
  return useSpacesMutation(
    async (api, { id, ...body }: { id: string; name?: string; color?: string; icon?: string }) =>
      unwrap(await api.PATCH("/api/spaces/{id}", { params: { path: { id } }, body })),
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

// ---------- The selected spaces ----------

/** The spaces the member selected, by id. */
export type SpaceView = Schemas["SpaceView"];

/**
 * The spaces the member selected in this household: every app shows what is in them. Saved on the
 * server, so every device, the assistant and the chat channels use the same ones.
 */
export function useSpaceView() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.spaceView(hid),
    enabled: !!hid,
    staleTime: 60_000,
    queryFn: async () => unwrap(await api.GET("/api/spaces/view")),
  });
}

/** Save the selection. Every list may then show different items, so every query refetches. */
export function useSetSpaceView() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  // Several in a row (⌘ or Ctrl held) are saved in order, and only the last one refetches or goes
  // back: an earlier one would put its own selection over the newer ones.
  const mutationKey = keys.spaceView(hid);
  const last = () => qc.isMutating({ mutationKey }) === 1;
  return useMutation({
    mutationKey,
    scope: { id: mutationKey.join("/") },
    mutationFn: async (view: SpaceView) =>
      unwrap(await api.PUT("/api/spaces/view", { body: view })),
    // Show the change at once, and put the last saved selection back if the server refuses it.
    onMutate: async (view) => {
      await qc.cancelQueries({ queryKey: keys.spaceView(hid) });
      const previous = qc.getQueryData<SpaceView>(keys.spaceView(hid));
      qc.setQueryData(keys.spaceView(hid), view);
      return { previous };
    },
    onError: (_e, _view, ctx) => {
      if (last()) qc.setQueryData(keys.spaceView(hid), ctx?.previous);
    },
    onSettled: () => {
      if (last()) return qc.invalidateQueries();
    },
  });
}

type SpaceRef = Pick<SpaceInfo, "id" | "kind" | "owner_user_id">;

/** Spaces as a member reads them: their own, Family, the shared ones, then children's. */
export function orderSpaces<S extends SpaceRef>(spaces: S[], me: string | undefined): S[] {
  const rank = (s: S) =>
    s.kind === "family" ? 1 : s.kind === "shared" ? 2 : s.owner_user_id === me ? 0 : 3;
  return [...spaces].sort((a, b) => rank(a) - rank(b));
}

/**
 * The spaces of `saved` the member still sees; their own and Family when none is left or nothing
 * was saved.
 */
export function selectionOf<S extends SpaceRef>(
  spaces: S[],
  saved: readonly string[] | undefined,
  me: string | undefined,
): S[] {
  const selected = spaces.filter((s) => saved?.includes(s.id));
  if (selected.length > 0) return selected;
  return spaces.filter(
    (s) => s.kind === "family" || (s.kind === "personal" && s.owner_user_id === me),
  );
}

/**
 * The spaces the member sees and the ones they selected (never none), with the changes the
 * selector makes. `unavailable` when the server can't keep a selection (an older server): it can't
 * be changed. `onError` hears about a change the server refused (the selection is then back to
 * what was saved).
 */
export function useSpaceSelection(onError?: (error: unknown) => void) {
  const me = useMe().data?.user.id;
  const spaces = orderSpaces(useSpaces().data ?? [], me);
  const saved = useSpaceView();
  const save = useSetSpaceView();
  const selected = selectionOf(spaces, saved.data?.selected, me);
  const write = (next: SpaceInfo[]) =>
    save.mutate({ selected: next.map((s) => s.id) }, { onError });
  return {
    spaces,
    selected,
    unavailable: saved.isError ? !saved.data : !!saved.data && !saved.data.selected,
    /** Select a space or take it out; the last selected one stays. */
    toggle: (id: string) => {
      const next = selected.some((s) => s.id === id)
        ? selected.filter((s) => s.id !== id)
        : spaces.filter((s) => s.id === id || selected.includes(s));
      if (next.length > 0) write(next);
    },
    selectAll: () => write(spaces),
    /** Switch to one space, in every app. */
    showOnly: (id: string) => {
      const next = spaces.filter((s) => s.id === id);
      // Already the only one: nothing to save, and no list to load again.
      if (next.length > 0 && (selected.length > 1 || selected[0]?.id !== id)) write(next);
    },
    /** Back to Mine and Family. */
    reset: () => write(selectionOf(spaces, undefined, me)),
  };
}

/** The spaces the member selected, for what only reads them (every item of a list does). */
export function useSelectedSpaces(): SpaceInfo[] {
  const me = useMe().data?.user.id;
  const spaces = useSpaces().data;
  const saved = useSpaceView().data?.selected;
  return useMemo(() => selectionOf(orderSpaces(spaces ?? [], me), saved, me), [spaces, saved, me]);
}

/** The ids of the selected spaces. */
export function useSelectedSpaceIds(): Set<string> {
  return new Set(useSelectedSpaces().map((s) => s.id));
}

/**
 * Whether an app marks what is in a space: only when several spaces are selected, so there is one to
 * tell from another, and never the member's own.
 */
export function useIsMarked(): (spaceId: string | null | undefined) => boolean {
  const of = useSpaceOf();
  // Until the selection is known, nothing is marked: a mark mustn't show, then go.
  const known = !useSpaceView().isPending;
  const several = useSelectedSpaces().length > 1;
  return useCallback(
    (spaceId) => {
      const { space, ownership } = of(spaceId);
      return known && several && !!space && ownership !== "mine";
    },
    [of, known, several],
  );
}

/** Whether the member may change what the space `id` holds. */
export function useCanEditIn(): (id: string) => boolean {
  const spaces = useSpaces().data;
  return (id) => spaces?.find((s) => s.id === id)?.role === "edit";
}

/** Whether the member may change things in `space` (`edit` role; their own and Family always). */
export function useCanEditSpace(space: Space): boolean {
  const spaces = useSpaces().data;
  if (space === "mine" || space === "family") return true;
  return spaces?.find((s) => s.id === space)?.role === "edit";
}
