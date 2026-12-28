import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import { useAppEnabled } from "./index";

export type ShoppingList = Schemas["ShoppingList"];
export type ShoppingItem = Schemas["ShoppingItem"];
export type Staple = Schemas["Staple"];

/** Aisles in store-walk order. */
export const AISLES = [
  "produce",
  "bakery",
  "dairy",
  "meat",
  "frozen",
  "pantry",
  "drinks",
  "household",
  "care",
  "other",
] as const;
export type Aisle = (typeof AISLES)[number];

export const shoppingKeys = {
  all: (hid: string | null) => ["shopping", hid] as const,
  items: (hid: string | null, list: string | null) => ["shopping", hid, "items", list] as const,
};

/** Lists; the server creates the first one, named `defaultName`, if there is none. */
export function useShoppingLists(defaultName: string, enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("shopping");
  return useQuery({
    queryKey: [...shoppingKeys.all(hid), "lists"],
    enabled: on && enabled,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/shopping/lists", { params: { query: { default_name: defaultName } } }),
      ),
  });
}

/** Items of a list; refreshed every few seconds while `live` so shoppers see each other. */
export function useShoppingItems(listId: string | null, live = false) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: shoppingKeys.items(hid, listId),
    queryFn: async () =>
      unwrap(
        await api.GET("/api/shopping/lists/{id}/items", {
          params: { path: { id: listId ?? "" } },
        }),
      ),
    enabled: !!listId,
    refetchInterval: live ? 5000 : false,
    placeholderData: keepPreviousData,
  });
}

export function useStaples(listId: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...shoppingKeys.all(hid), "staples", listId],
    queryFn: async () =>
      unwrap(
        await api.GET("/api/shopping/lists/{id}/suggestions", {
          params: { path: { id: listId ?? "" } },
        }),
      ),
    enabled: !!listId,
  });
}

function useShoppingMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSettled: () => qc.invalidateQueries({ queryKey: shoppingKeys.all(hid) }),
  });
}

export function useCreateShoppingList() {
  return useShoppingMutation(async (api, body: Schemas["NewList"]) =>
    unwrap(await api.POST("/api/shopping/lists", { body })),
  );
}

export function useRenameShoppingList() {
  return useShoppingMutation(async (api, { id, ...body }: { id: string } & Schemas["UpdateList"]) =>
    unwrap(await api.PATCH("/api/shopping/lists/{id}", { params: { path: { id } }, body })),
  );
}

export function useDeleteShoppingList() {
  return useShoppingMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/shopping/lists/{id}", { params: { path: { id } } })),
  );
}

/** Add free text such as `lait, 2 kg pommes`. */
export function useAddShoppingItems() {
  return useShoppingMutation(async (api, { listId, text }: { listId: string; text: string }) =>
    unwrap(
      await api.POST("/api/shopping/lists/{id}/items", {
        params: { path: { id: listId } },
        body: { text },
      }),
    ),
  );
}

export function useClearShoppingList() {
  return useShoppingMutation(async (api, listId: string) =>
    unwrap(await api.POST("/api/shopping/lists/{id}/clear", { params: { path: { id: listId } } })),
  );
}

export function useDeleteShoppingItem() {
  return useShoppingMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/shopping/items/{id}", { params: { path: { id } } })),
  );
}

type ItemPatch = Schemas["UpdateItem"] & { id: string; listId: string };

/** Update an item; the list reflects the change at once and rolls back on error. */
export function useUpdateShoppingItem() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({ id, listId: _, ...body }: ItemPatch) =>
      unwrap(await api.PATCH("/api/shopping/items/{id}", { params: { path: { id } }, body })),
    onMutate: async ({ id, listId, ...patch }: ItemPatch) => {
      const key = shoppingKeys.items(hid, listId);
      await qc.cancelQueries({ queryKey: key });
      const prev = qc.getQueryData<ShoppingItem[]>(key);
      qc.setQueryData<ShoppingItem[]>(key, (items) =>
        items?.map((i) =>
          i.id === id
            ? {
                ...i,
                ...Object.fromEntries(Object.entries(patch).filter(([, v]) => v != null)),
                checked_at: patch.checked ? new Date().toISOString() : i.checked_at,
              }
            : i,
        ),
      );
      return { prev, key };
    },
    onError: (_e, _v, ctx) => {
      if (ctx) qc.setQueryData(ctx.key, ctx.prev);
    },
    onSettled: () => qc.invalidateQueries({ queryKey: shoppingKeys.all(hid) }),
  });
}
