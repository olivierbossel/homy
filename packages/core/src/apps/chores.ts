import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { isoDay } from "../format";
import { useApi, useSession } from "../provider";
import { useAppEnabled } from "./index";

export type Chore = Schemas["Chore"];
export type ChoreBoard = Schemas["ChoreBoard"];
export type PendingChore = Schemas["PendingChore"];
export type Pocket = Schemas["Pocket"];
export type PocketEntry = Schemas["PocketEntry"];
export type ChoreRepeats = "once" | "daily" | "weekly";
export const CHORE_REPEATS: ChoreRepeats[] = ["daily", "weekly", "once"];

const choreKeys = {
  all: (hid: string | null) => ["chores", hid] as const,
  board: (hid: string | null, day: string) => ["chores", hid, "board", day] as const,
  pockets: (hid: string | null, day: string) => ["chores", hid, "pockets", day] as const,
  entries: (hid: string | null, userId: string) => ["chores", hid, "entries", userId] as const,
};

/** This period's chores (the member's local day), and for parents the ticks waiting for them. */
export function useChores() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("chores");
  const today = isoDay();
  return useQuery({
    queryKey: choreKeys.board(hid, today),
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/chores", { params: { query: { today } } })),
  });
}

/** Pocket money: every child's for parents, their own for a child, none for other adults. */
export function usePockets() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("chores");
  const today = isoDay();
  return useQuery({
    queryKey: choreKeys.pockets(hid, today),
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/pocket", { params: { query: { today } } })),
  });
}

export function usePocketEntries(userId: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: choreKeys.entries(hid, userId ?? ""),
    enabled: !!userId,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/pocket/{user_id}/entries", {
          params: { path: { user_id: userId ?? "" } },
        }),
      ),
  });
}

function useChoresMutation<T, R>(
  fn: (api: ReturnType<typeof useApi>, arg: T, today: string) => Promise<R>,
) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg, isoDay()),
    onSettled: () => {
      // What a child ticked waits in the Inbox.
      void qc.invalidateQueries({ queryKey: ["inbox", hid] });
      return qc.invalidateQueries({ queryKey: choreKeys.all(hid) });
    },
  });
}

export function useCreateChore() {
  return useChoresMutation(async (api, body: Schemas["NewChore"]) =>
    unwrap(await api.POST("/api/chores", { body })),
  );
}

export function useUpdateChore() {
  return useChoresMutation(async (api, { id, ...body }: { id: string } & Schemas["UpdateChore"]) =>
    unwrap(await api.PATCH("/api/chores/{id}", { params: { path: { id } }, body })),
  );
}

export function useArchiveChore() {
  return useChoresMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/chores/{id}", { params: { path: { id } } })),
  );
}

/** Tick (`done: true`) or untick a chore for this period. */
/** Whether a member may tick a chore or take the tick back: a child only their own, until approved. */
export function canTickChore(
  chore: Schemas["Chore"],
  me: string | undefined,
  parent: boolean,
): boolean {
  const mine = !chore.assignee_id || chore.assignee_id === me;
  const waiting = chore.done?.status === "pending" && chore.done.done_by === me;
  return parent || (mine && (!chore.done || waiting));
}

export function useTickChore() {
  return useChoresMutation(async (api, { id, done }: { id: string; done: boolean }, today) => {
    const opts = { params: { path: { id }, query: { today } } };
    return done
      ? unwrap(await api.POST("/api/chores/{id}/done", opts))
      : unwrap(await api.DELETE("/api/chores/{id}/done", opts));
  });
}

/** A parent approves (paying the reward) or rejects a child's tick. */
export function useDecideChore() {
  return useChoresMutation(
    async (api, { completionId, approve }: { completionId: string; approve: boolean }, today) =>
      unwrap(
        await api.POST("/api/chores/completions/{id}", {
          params: { path: { id: completionId }, query: { today } },
          body: { approve },
        }),
      ),
  );
}

export function useAddPocketEntry() {
  return useChoresMutation(
    async (api, { userId, ...body }: { userId: string } & Schemas["NewEntry"], today) =>
      unwrap(
        await api.POST("/api/pocket/{user_id}/entries", {
          params: { path: { user_id: userId }, query: { today } },
          body,
        }),
      ),
  );
}

/** Set (`amount_minor` given) or stop (`null`) a child's allowance. */
export function useSetAllowance() {
  return useChoresMutation(
    async (
      api,
      { userId, allowance }: { userId: string; allowance: Schemas["SetAllowance"] | null },
      today,
    ) =>
      allowance
        ? unwrap(
            await api.PUT("/api/pocket/{user_id}/allowance", {
              params: { path: { user_id: userId }, query: { today } },
              body: allowance,
            }),
          )
        : unwrap(
            await api.DELETE("/api/pocket/{user_id}/allowance", {
              params: { path: { user_id: userId } },
            }),
          ),
  );
}
