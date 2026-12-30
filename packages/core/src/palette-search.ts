import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, type QueryKey, useQueries, useQuery } from "@tanstack/react-query";
import { useCallback, useEffect, useState } from "react";
import { type AppId, useEnabledApps } from "./apps";
import { calendarKeys, type Occurrence } from "./apps/calendar";
import { useChores } from "./apps/chores";
import { type Contact, useContacts } from "./apps/contacts";
import {
  type Album,
  type Person,
  type Photo,
  photoKeys,
  useAlbums,
  usePeople,
} from "./apps/photos";
import { shoppingKeys, useShoppingLists } from "./apps/shopping";
import { type Subscription, useSubscriptions } from "./apps/subscriptions";
import { type TodoList, type TodoTask, todoKeys, useTodoLists } from "./apps/todo";
import { localTimeZone } from "./format";
import { useAiSettings } from "./hooks/ai";
import { useIsGuest } from "./hooks/members";
import { foldText, matchScore, usePaletteOwner } from "./palette";
import { useApi, useHomy, useSession } from "./provider";
import { RECENTS_KEY } from "./session";
import { useSelectedSpaceIds, useSpaces } from "./spaces";

/** What the palette finds in the apps, and the items opened lately. */

/** Where a found item is: an app, or Files. */
export type FoundIn = AppId | "files";

/** An item the palette found, as its app describes it. */
export type Found = {
  id: string;
  title: string;
  spaceId?: string;
  /** Found by its content or a likeness, not by its title: never what Enter opens by default. */
  loose?: boolean;
} & (
  | { kind: "contact"; item: Contact }
  | { kind: "event"; item: Occurrence }
  | { kind: "photo"; item: Photo }
  | { kind: "album"; item: Album }
  | { kind: "person"; item: Person }
  | { kind: "document"; item: Schemas["Document"] }
  | { kind: "folder"; item: Schemas["TreeFolder"] }
  | { kind: "file"; item: Schemas["TreeFile"] }
  | { kind: "bill"; item: Schemas["Invoice"] }
  | { kind: "transaction"; item: Schemas["Transaction"] }
  | { kind: "company"; item: Schemas["Merchant"] }
  | { kind: "subscription"; item: Subscription }
  | { kind: "shopping"; item: Schemas["ShoppingItem"]; list: string }
  | { kind: "todo"; item: TodoTask; list: string }
  | { kind: "todo_list"; item: TodoList }
  | { kind: "chore"; item: Schemas["Chore"] }
);
export type FoundKind = Found["kind"];

export interface FoundGroup {
  in: FoundIn;
  items: Found[];
  /** There are others. */
  more: boolean;
  /** Still looking. */
  pending: boolean;
  /** This app could not answer; the others still do. */
  failed: boolean;
}

/** Letters before anything is looked for, and before photos are searched by what they show. */
export const SEARCH_FROM = 2;
const PHOTOS_FROM = 3;
/** Items shown for each app, and when looking in one only. */
const SHOWN = 5;
const SHOWN_ALONE = 20;

/** The order of the apps' results, whatever answers first: nothing jumps. */
const ORDER: readonly FoundIn[] = [
  "contacts",
  "calendar",
  "documents",
  "photos",
  "money",
  "shopping",
  "todo",
  "chores",
  "files",
];

/** The items whose text matches, closest first. */
export function closest<T>(
  items: readonly T[] | undefined,
  q: string,
  text: (item: T) => string,
): T[] {
  return (items ?? [])
    .map((item) => ({ item, score: matchScore(text(item), q) }))
    .filter((x) => x.score > 0)
    .sort((a, b) => b.score - a.score)
    .map((x) => x.item);
}

/** All a contact is found by. A phone number is also written without its spaces. */
export function contactText(
  c: Pick<
    Contact,
    "name" | "organization" | "nickname" | "job_title" | "emails" | "phones" | "tags"
  >,
): string {
  const phones = c.phones.flatMap((p) => [p.value, p.value.replace(/\s/g, "")]);
  const emails = c.emails.map((e) => e.value);
  return [c.name, c.organization, c.nickname, c.job_title, ...emails, ...phones, ...c.tags]
    .filter(Boolean)
    .join(" ");
}

/** Interleave lists, so that each kind of thing an app finds has its place among the few shown. */
export function mix<T>(...lists: T[][]): T[] {
  const out: T[] = [];
  for (let i = 0; lists.some((l) => i < l.length); i++)
    for (const l of lists) if (i < l.length) out.push(l[i] as T);
  return out;
}

/** What one route answers to the words, under its app's key so that changes there refresh it. */
function useFind<T>(
  words: string,
  key: QueryKey,
  enabled: boolean,
  queryFn: (o: { signal: AbortSignal }) => Promise<T>,
) {
  return useQuery({
    queryKey: [...key, "palette", words],
    enabled,
    placeholderData: keepPreviousData,
    queryFn,
  });
}

/**
 * What the apps hold that answers `q`, in the spaces the member selected: every app that is on, or
 * only `only`. Each app answers in its own time; `q` is best given once typing pauses. `defaultList`
 * names a household's first shopping list (`useShoppingLists`).
 */
export function usePaletteSearch(
  q: string,
  only: FoundIn | null,
  defaultList: string,
): FoundGroup[] {
  const shown = only ? SHOWN_ALONE : SHOWN;
  // One more is asked for, to know whether there are others.
  const asking = shown + 1;
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const apps = useEnabledApps();
  const guest = useIsGuest();
  const photoWords = useAiSettings().data?.capabilities.find(
    (c) => c.capability === "photo_vision",
  )?.source;
  const query = q.trim();
  const ready = foldText(query).length >= SEARCH_FROM;
  const looks = (app: FoundIn) =>
    ready && (!only || only === app) && (app === "files" ? !guest : apps.includes(app));

  const contacts = useFind(query, ["contacts", hid], looks("contacts"), async ({ signal }) =>
    unwrap(await api.GET("/api/contacts", { signal, params: { query: { q: query } } })),
  );
  const events = useFind(query, calendarKeys.all(hid), looks("calendar"), async ({ signal }) =>
    unwrap(
      await api.GET("/api/events/search", {
        signal,
        params: { query: { q: query, tz: localTimeZone(), limit: asking } },
      }),
    ),
  );
  const documents = useFind(query, ["documents", hid], looks("documents"), async ({ signal }) =>
    unwrap(
      await api.GET("/api/documents", { signal, params: { query: { q: query, limit: asking } } }),
    ),
  );
  const photos = useFind(
    query,
    photoKeys.all(hid),
    looks("photos") && query.length >= PHOTOS_FROM && !!photoWords && photoWords !== "off",
    async ({ signal }) =>
      unwrap(
        await api.GET("/api/photos/search", {
          signal,
          params: { query: { q: query, limit: asking } },
        }),
      ),
  );
  const bills = useFind(query, ["invoices", hid], looks("money"), async ({ signal }) =>
    unwrap(
      await api.GET("/api/invoices", {
        signal,
        params: { query: { q: query, status: "all", limit: asking } },
      }),
    ),
  );
  const transactions = useFind(query, ["transactions", hid], looks("money"), async ({ signal }) =>
    unwrap(
      await api.GET("/api/transactions", {
        signal,
        params: { query: { q: query, limit: asking } },
      }),
    ),
  );
  const companies = useFind(query, ["merchants", hid], looks("money"), async ({ signal }) =>
    unwrap(await api.GET("/api/merchants", { signal, params: { query: { q: query } } })),
  );
  const files = useFind(
    query,
    ["households", hid, "files-search"],
    looks("files"),
    async ({ signal }) =>
      unwrap(await api.GET("/api/files/search", { signal, params: { query: { q: query } } })),
  );
  // Short lists, which the apps load whole.
  const albums = useAlbums();
  const people = usePeople();
  const chores = useChores();
  const subscriptions = useSubscriptions("current", looks("money"));
  const lists = useShoppingLists(defaultList, looks("shopping"));
  const bought = useQueries({
    queries: (looks("shopping") ? (lists.data ?? []) : []).map((l) => ({
      queryKey: shoppingKeys.items(hid, l.id),
      queryFn: async () =>
        unwrap(await api.GET("/api/shopping/lists/{id}/items", { params: { path: { id: l.id } } })),
    })),
  });

  const todoLists = useTodoLists(looks("todo"));
  const todos = useQueries({
    queries: (looks("todo") ? (todoLists.data ?? []) : []).map((l) => ({
      queryKey: todoKeys.list(hid, l.id),
      queryFn: async () =>
        unwrap(await api.GET("/api/todo/lists/{id}", { params: { path: { id: l.id } } })),
    })),
  });

  // The server also finds names that only look alike, for typing mistakes. Among every app they
  // would come before what really holds the words, so they are kept for one app alone. It also
  // leaves out what answered the words before these, until the new answer comes.
  const holding = <T>(items: T[], text: (item: T) => string) =>
    only ? items : closest(items, query, text);

  const loose = (title: string) => matchScore(title, query) === 0;

  const found = (app: FoundIn): Found[] => {
    switch (app) {
      case "contacts": {
        // By name first, then by what else matched (a phone number, a company…).
        const all = contacts.data ?? [];
        const named = closest(all, query, (c) => c.name);
        const others = holding(all, contactText).filter((c) => !named.includes(c));
        return [...named, ...others].slice(0, asking).map((item) => ({
          kind: "contact",
          id: item.id,
          title: item.name,
          spaceId: item.space_id,
          item,
        }));
      }
      case "calendar":
        return holding(events.data ?? [], (o) => `${o.title} ${o.location}`).map((item) => ({
          kind: "event",
          id: item.ref_id,
          title: item.title,
          spaceId: item.space_id ?? undefined,
          item,
        }));
      case "documents":
        return (documents.data?.items ?? []).map((item) => ({
          kind: "document",
          loose: loose(item.title),
          id: item.id,
          title: item.title,
          spaceId: item.space_id,
          item,
        }));
      case "photos":
        return [
          ...closest(people.data, query, (p) => p.name ?? "")
            .slice(0, 2)
            .map((item): Found => ({ kind: "person", id: item.id, title: item.name ?? "", item })),
          ...closest(albums.data, query, (a) => a.name)
            .slice(0, 2)
            .map(
              (item): Found => ({
                kind: "album",
                id: item.id,
                title: item.name,
                spaceId: item.space_id,
                item,
              }),
            ),
          ...(photos.isEnabled ? (photos.data?.items ?? []) : []).map(
            (item): Found => ({
              kind: "photo",
              loose: loose(item.caption || item.filename),
              id: item.id,
              title: item.caption || item.filename,
              spaceId: item.space_id,
              item,
            }),
          ),
        ];
      case "money":
        return mix<Found>(
          holding(bills.data?.items ?? [], (b) => `${b.payee} ${b.reference} ${b.notes}`).map(
            (item) => ({
              kind: "bill",
              id: item.id,
              title: item.payee,
              spaceId: item.space_id,
              item,
            }),
          ),
          closest(subscriptions.data, query, (s) => s.name).map((item) => ({
            kind: "subscription",
            id: item.id,
            title: item.name,
            spaceId: item.space_id,
            item,
          })),
          closest(companies.data, query, (m) => `${m.name} ${m.aliases.join(" ")}`).map((item) => ({
            kind: "company",
            id: item.id,
            title: item.name,
            item,
          })),
          holding(
            transactions.data?.items ?? [],
            (x) => `${x.payee} ${x.description} ${x.notes}`,
          ).map((item) => ({
            kind: "transaction",
            id: item.id,
            title: item.payee || item.description,
            item,
          })),
        );
      case "shopping": {
        const all = (lists.data ?? []).flatMap((list, i) =>
          (bought[i]?.data ?? []).map((item) => ({ item, list })),
        );
        return closest(all, query, (x) => x.item.name).map(({ item, list }) => ({
          kind: "shopping",
          id: item.id,
          title: item.name,
          spaceId: list.space_id,
          list: list.name,
          item,
        }));
      }
      case "todo": {
        const all = todos.flatMap((d) =>
          (d.data?.tasks ?? []).map((item) => ({ item, list: d.data?.list })),
        );
        // What is still to do comes first.
        const tasks = closest(all, query, (x) => x.item.title);
        return [
          ...closest(todoLists.data, query, (l) => l.name)
            .slice(0, 2)
            .map(
              (item): Found => ({
                kind: "todo_list",
                id: item.id,
                title: item.name,
                spaceId: item.space_id,
                item,
              }),
            ),
          ...[
            ...tasks.filter((x) => !x.item.completed_at),
            ...tasks.filter((x) => x.item.completed_at),
          ].map(
            ({ item, list }): Found => ({
              kind: "todo",
              id: item.id,
              title: item.title,
              spaceId: list?.space_id,
              list: list?.name ?? "",
              item,
            }),
          ),
        ];
      }
      case "chores":
        return closest(chores.data?.chores, query, (c) => c.title).map((item) => ({
          kind: "chore",
          id: item.id,
          title: item.title,
          item,
        }));
      // Its chores and tasks are found in their own apps.
      case "rewards":
        return [];
      case "files": {
        const r = files.data;
        return [
          ...(r?.folders ?? [])
            .slice(0, 2)
            .map((item): Found => ({ kind: "folder", id: item.path, title: item.name, item })),
          ...(r?.files ?? [])
            .slice(0, asking)
            .map((item): Found => ({ kind: "file", id: item.path, title: item.name, item })),
        ];
      }
    }
  };
  const asked: Record<FoundIn, { isFetching: boolean; isError: boolean; isEnabled: boolean }[]> = {
    contacts: [contacts],
    calendar: [events],
    documents: [documents],
    photos: [photos],
    money: [bills, transactions, companies, subscriptions],
    shopping: [lists, ...bought],
    todo: [todoLists, ...todos],
    chores: [],
    rewards: [],
    files: [files],
  };
  return ORDER.filter(looks).map((app) => {
    const items = found(app);
    return {
      in: app,
      items: items.slice(0, shown),
      more: items.length > shown,
      pending: asked[app].some((x) => x.isEnabled && x.isFetching),
      failed: asked[app].some((x) => x.isEnabled && x.isError),
    };
  });
}

/** Where the server has one item of a kind; the others have no address of their own. */
const ONE = {
  contact: "/api/contacts/{id}",
  event: "/api/events/{id}",
  photo: "/api/photos/{id}",
  document: "/api/documents/{id}",
  bill: "/api/invoices/{id}",
  transaction: "/api/transactions/{id}",
  company: "/api/merchants/{id}",
  subscription: "/api/subscriptions/{id}",
  todo: "/api/todo/tasks/{id}",
  todo_list: "/api/todo/lists/{id}",
} as const satisfies Partial<Record<FoundKind, string>>;

/** Whether an item is gone (deleted, or no longer the member's to see). Unsure means it isn't. */
export function useIsGone(): (kind: FoundKind, id: string) => Promise<boolean> {
  const api = useApi();
  return async (kind, id) => {
    const path = (ONE as Partial<Record<FoundKind, (typeof ONE)[keyof typeof ONE]>>)[kind];
    if (!path) return false;
    try {
      const { response } = await api.GET(path, { params: { path: { id } } });
      return response.status === 404;
    } catch {
      return false;
    }
  };
}

// ---------------------------------------------------------------- recents

/** An item the member opened: enough to show it and open it again. */
export interface Recent {
  kind: FoundKind;
  id: string;
  title: string;
  spaceId?: string;
}

const MAX_RECENTS = 20;

/** Where each kind of thing is. */
export const KIND_IN: Record<FoundKind, FoundIn> = {
  contact: "contacts",
  event: "calendar",
  photo: "photos",
  album: "photos",
  person: "photos",
  document: "documents",
  folder: "files",
  file: "files",
  bill: "money",
  transaction: "money",
  company: "money",
  subscription: "money",
  shopping: "shopping",
  todo: "todo",
  todo_list: "todo",
  chore: "chores",
};

/** The item first, once, and the oldest ones forgotten. */
export function addRecent(recents: Recent[], r: Recent): Recent[] {
  return [r, ...recents.filter((x) => x.kind !== r.kind || x.id !== r.id)].slice(0, MAX_RECENTS);
}

type AllRecents = Record<string, Recent[]>;

function parseRecents(raw: string | null): AllRecents {
  try {
    const v = JSON.parse(raw ?? "{}") as unknown;
    return v && typeof v === "object" && !Array.isArray(v) ? (v as AllRecents) : {};
  } catch {
    return {};
  }
}

/** Add an item to what the member opened lately, or take out one that is gone. */
export function useRemember(): {
  remember: (r: Recent) => void;
  forget: (r: Pick<Recent, "kind" | "id">) => void;
} {
  const { storage, session } = useHomy();
  const owner = usePaletteOwner();
  const change = useCallback(
    async (next: (mine: Recent[]) => Recent[]) => {
      if (!owner) return;
      const all = parseRecents(await storage.getItem(RECENTS_KEY));
      // Signed out meanwhile: nothing is kept.
      if (!session.getState().token) return;
      await storage.setItem(
        RECENTS_KEY,
        JSON.stringify({ ...all, [owner]: next(all[owner] ?? []) }),
      );
    },
    [storage, session, owner],
  );
  const remember = useCallback(
    ({ kind, id, title, spaceId }: Recent) =>
      void change((mine) => addRecent(mine, { kind, id, title, spaceId })),
    [change],
  );
  const forget = useCallback(
    (r: Pick<Recent, "kind" | "id">) =>
      void change((mine) => mine.filter((x) => x.kind !== r.kind || x.id !== r.id)),
    [change],
  );
  return { remember, forget };
}

/** Remember an item a page shows, once its name is known. */
export function useRecentItem(item: Recent | null | undefined) {
  const { remember } = useRemember();
  const { kind, id, title, spaceId } = item ?? {};
  useEffect(() => {
    if (kind && id && title) remember({ kind, id, title, spaceId });
  }, [kind, id, title, spaceId, remember]);
}

/** What the member opened lately, of the apps that are on and the spaces they selected. */
export function useRecents(): Recent[] {
  const { storage } = useHomy();
  const owner = usePaletteOwner();
  const apps = useEnabledApps();
  const guest = useIsGuest();
  const spacesKnown = !!useSpaces().data;
  const shown = useSelectedSpaceIds();
  const [mine, setMine] = useState<Recent[]>([]);
  useEffect(() => {
    let stale = false;
    setMine([]);
    if (owner)
      void Promise.resolve(storage.getItem(RECENTS_KEY)).then(
        (raw) => !stale && setMine(parseRecents(raw)[owner] ?? []),
      );
    return () => {
      stale = true;
    };
  }, [storage, owner]);
  return mine.filter((r) => {
    const where = KIND_IN[r.kind];
    const on = where === "files" ? !guest : apps.includes(where);
    return on && (!r.spaceId || (spacesKnown && shown.has(r.spaceId)));
  });
}

/** Files and contacts the member marked as favourites. */
export function usePaletteFavorites(enabled: boolean): Recent[] {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const apps = useEnabledApps();
  const guest = useIsGuest();
  const contacts = useContacts({ favorite: true }, enabled && apps.includes("contacts")).data;
  // The same query as the Files page's (`useFilesFavorites`).
  const files = useQuery({
    queryKey: ["households", hid, "files-favorites"],
    enabled: enabled && !guest,
    queryFn: async () => unwrap(await api.GET("/api/files/favorites")),
  }).data;
  return [
    ...(contacts ?? []).map(
      (c): Recent => ({ kind: "contact", id: c.id, title: c.name, spaceId: c.space_id }),
    ),
    ...(files ?? []).map(
      (f): Recent => ({ kind: f.folder ? "folder" : "file", id: f.path, title: f.name }),
    ),
  ];
}
