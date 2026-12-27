import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback } from "react";
import { COLOR_NAMES, type Color } from "./colors";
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
export type SpaceLook = { color: Color; icon: SpaceIconName };

/** A space's color and icon, with sensible ones for a name this app doesn't know yet. */
export function lookOf(space: Pick<SpaceInfo, "kind" | "color" | "icon"> | undefined): SpaceLook {
  const kind = space?.kind ?? "family";
  const known = SPACE_ICONS.find((i) => i === space?.icon);
  return {
    color: COLOR_NAMES.find((c) => c === space?.color) ?? "blue",
    icon: known ?? (kind === "family" ? "users" : kind === "personal" ? "lock" : "group"),
  };
}

/** Whether the member chooses the space's color and icon, which everyone then sees. */
export function useCanStyleSpace(): (space: SpaceInfo) => boolean {
  const me = useMe().data;
  return (space) => {
    if (space.kind === "family") return me?.role === "owner" || me?.role === "admin";
    if (space.kind === "personal") return !!me && space.owner_user_id === me.user.id;
    return space.role === "edit";
  };
}

/** The space the member chose for new items in their preferences, if they did. */
function useChosenSpace(): Space | null {
  const chosen = usePreferences()?.default_space;
  return chosen === "mine" || chosen === "family" ? chosen : null;
}

/**
 * The space new items go to unless the member picks another: the lens's focus space when they
 * can add to it, else the space they chose in their preferences, else their own. Sharing is always
 * a choice: nothing defaults to Family.
 */
export function useDefaultSpace(): Space {
  const preferred = useChosenSpace() ?? "mine";
  const focus = useFocusSpace();
  const canEdit = useCanEditSpace(focus ?? preferred);
  return focus && canEdit ? focus : preferred;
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

// ---------- The space lens ----------

/** What the member shows of their spaces: the hidden ones and the focus space, by id. */
export type SpaceView = Schemas["SpaceView"];

/**
 * The member's space lens in this household: the spaces hidden from every list, and the focus
 * space that scoped views read and new items go to. Saved on the server, so every device, the
 * assistant and the chat channels use the same one.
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

/** Save the lens. Every list may then show different items, so every query refetches. */
export function useSetSpaceView() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (view: SpaceView) =>
      unwrap(await api.PUT("/api/spaces/view", { body: view })),
    // Show the change at once, and put the last saved lens back if the server refuses it.
    onMutate: async (view) => {
      await qc.cancelQueries({ queryKey: keys.spaceView(hid) });
      const previous = qc.getQueryData<SpaceView>(keys.spaceView(hid));
      qc.setQueryData(keys.spaceView(hid), view);
      return { previous };
    },
    onError: (_e, _view, ctx) => qc.setQueryData(keys.spaceView(hid), ctx?.previous),
    onSettled: () => qc.invalidateQueries(),
  });
}

/**
 * What a lens shows of `spaces`: hidden ids of spaces the member no longer sees are ignored,
 * hiding every space shows them all, and a focus that is hidden or gone is dropped.
 */
export function lensOf<S extends { id: string }>(
  spaces: S[],
  view: SpaceView,
): { shown: S[]; hidden: string[]; focus: string | null } {
  const hidden = view.hidden.filter((id) => spaces.some((s) => s.id === id));
  const visible = spaces.filter((s) => !hidden.includes(s.id));
  const shown = visible.length > 0 ? visible : spaces;
  const focus = view.focus && shown.some((s) => s.id === view.focus) ? view.focus : null;
  return { shown, hidden: visible.length > 0 ? hidden : [], focus };
}

/**
 * The lens as a member sees it: the shown spaces (never none), whether some are hidden, and the
 * changes the selector makes. `unavailable` when the server can't keep a lens (an older server):
 * everything shows and nothing can be changed. `onError` hears about a change the server refused
 * (the lens is then back to what was saved).
 */
export function useSpaceLens(onError?: (error: unknown) => void) {
  const spaces = useSpaces().data ?? [];
  const saved = useSpaceView();
  const view = saved.data ?? { hidden: [], focus: null };
  const save = useSetSpaceView();
  const { shown, hidden, focus } = lensOf(spaces, view);
  const write = (next: SpaceView) => save.mutate(next, { onError });
  return {
    spaces,
    shown,
    hidden,
    focus,
    unavailable: saved.isError && !saved.data,
    /** Show or hide one space; the last shown space stays shown. */
    toggle: (id: string) => {
      const next = hidden.includes(id) ? hidden.filter((h) => h !== id) : [...hidden, id];
      if (next.length >= spaces.length) return;
      write({ hidden: next, focus: focus && next.includes(focus) ? null : focus });
    },
    /** Make a space the focus (shown if it was hidden); `null` goes back to the default. */
    setFocus: (id: string | null) =>
      write({ hidden: id ? hidden.filter((h) => h !== id) : hidden, focus: id }),
    showAll: () => write({ hidden: [], focus }),
    /** Show one space only, in every app. */
    showOnly: (id: string) =>
      write({
        hidden: spaces.filter((s) => s.id !== id).map((s) => s.id),
        focus: focus === id ? focus : null,
      }),
  };
}

/** The ids of the spaces the lens shows. */
export function useShownSpaceIds(): Set<string> {
  const { shown } = useSpaceLens();
  return new Set(shown.map((s) => s.id));
}

/** The lens's focus space as forms name it (`mine`, `family` or an id), when one is picked. */
export function useFocusSpace(): Space | null {
  const { focus } = useSpaceLens();
  const word = useSpaceWord();
  return focus ? word(focus) : null;
}

/**
 * The one space a scoped view shows (a budget, net worth, the month review): the lens's focus
 * space, else the space the member chose for new items, else Family (what a household looks at
 * together, unlike where new items go). Every scoped view reads it, and setting it changes
 * the focus of the lens.
 */
export function useViewSpace(): [Space, (space: Space) => void] {
  const preferred = useChosenSpace() ?? "family";
  const focus = useFocusSpace();
  const { spaces, setFocus } = useSpaceLens();
  const me = useMe().data?.user.id;
  const set = useCallback(
    (next: Space) => {
      const id =
        next === "family"
          ? spaces.find((s) => s.kind === "family")?.id
          : next === "mine"
            ? spaces.find((s) => s.kind === "personal" && s.owner_user_id === me)?.id
            : next;
      if (id) setFocus(id);
    },
    [spaces, me, setFocus],
  );
  return [focus ?? preferred, set];
}

/** Whether the member may change things in `space` (`edit` role; their own and Family always). */
export function useCanEditSpace(space: Space): boolean {
  const spaces = useSpaces().data;
  if (space === "mine" || space === "family") return true;
  return spaces?.find((s) => s.id === space)?.role === "edit";
}
