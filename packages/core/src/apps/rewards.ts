import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { currencyDigits, isoDay, parseMoney } from "../format";
import { useApi, useSession } from "../provider";
import { useAppEnabled } from "./index";

export type RewardPage = Schemas["RewardPage"];
export type RewardOffer = Schemas["RewardOffer"];
export type RewardWin = Schemas["RewardWin"];
export type RewardPrize = Schemas["RewardPrize"];
export type NewReward = Schemas["NewReward"];
export type Pocket = Schemas["Pocket"];
export type PocketEntry = Schemas["PocketEntry"];

/** What a member offers beside the reward of a chore or a task. */
export const REWARD_KINDS = ["challenge", "streak", "family"] as const;
export type RewardKind = (typeof REWARD_KINDS)[number];

export const rewardKeys = {
  all: (hid: string | null) => ["rewards", hid] as const,
  page: (hid: string | null, member: string | null, day: string) =>
    ["rewards", hid, "page", member, day] as const,
  entries: (hid: string | null, userId: string) => ["rewards", hid, "entries", userId] as const,
};

// ---------------------------------------------------------------- prizes

/** What a member writes for a prize: nothing, money, or something in words. */
export interface PrizeDraft {
  kind: "none" | "money" | "words";
  text: string;
}

export const prizeDraft = (
  amountMinor?: number | null,
  prize?: string | null,
  currency = "CHF",
): PrizeDraft =>
  prize
    ? { kind: "words", text: prize }
    : amountMinor
      ? { kind: "money", text: String(amountMinor / 10 ** currencyDigits(currency)) }
      : { kind: "none", text: "" };

/** The prize written: `null` for none, `undefined` while it isn't complete. */
export function readPrize(d: PrizeDraft, currency: string): RewardPrize | null | undefined {
  if (d.kind === "none") return null;
  if (d.kind === "words") {
    const prize = d.text.trim();
    return prize ? { prize } : undefined;
  }
  const amount_minor = parseMoney(d.text, currency);
  return amount_minor && amount_minor > 0 ? { amount_minor } : undefined;
}

// ---------------------------------------------------------------- reading

/** What a member (a child, for parents) can win and has won, and what waits for the one who looks. */
export function useRewards(member: string | null = null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("rewards");
  const today = isoDay();
  return useQuery({
    queryKey: rewardKeys.page(hid, member, today),
    enabled: on,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/rewards", {
          params: { query: { today, ...(member && { member }) } },
        }),
      ),
  });
}

export function usePocketEntries(userId: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: rewardKeys.entries(hid, userId ?? ""),
    enabled: !!userId,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/pocket/{user_id}/entries", {
          params: { path: { user_id: userId ?? "" } },
        }),
      ),
  });
}

// ---------------------------------------------------------------- changing

function useRewardsMutation<T, R>(
  fn: (api: ReturnType<typeof useApi>, arg: T, today: string) => Promise<R>,
) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg, isoDay()),
    onSettled: () => {
      // What a child says is done waits in the Inbox.
      void qc.invalidateQueries({ queryKey: ["inbox", hid] });
      return qc.invalidateQueries({ queryKey: rewardKeys.all(hid) });
    },
  });
}

export function useOfferReward() {
  return useRewardsMutation(async (api, body: NewReward, today) =>
    unwrap(await api.POST("/api/rewards", { params: { query: { today } }, body })),
  );
}

export function useUpdateReward() {
  return useRewardsMutation(
    async (api, { id, ...body }: { id: string } & Schemas["UpdateReward"]) =>
      unwrap(await api.PATCH("/api/rewards/{id}", { params: { path: { id } }, body })),
  );
}

/** Offer it no more; what was won stays. */
export function useEndReward() {
  return useRewardsMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/rewards/{id}", { params: { path: { id } } })),
  );
}

/** How many times a challenge is done. At its target it is won, or waits for a parent. */
export function useRewardProgress() {
  return useRewardsMutation(
    async (api, { id, ...body }: { id: string } & Schemas["RewardProgress"], today) =>
      unwrap(
        await api.POST("/api/rewards/{id}/progress", {
          params: { path: { id }, query: { today } },
          body,
        }),
      ),
  );
}

/** A parent says that a goal of the family is reached. */
export function useRewardReached() {
  return useRewardsMutation(async (api, id: string, today) =>
    unwrap(
      await api.POST("/api/rewards/{id}/reached", { params: { path: { id }, query: { today } } }),
    ),
  );
}

/** A parent agrees that it was done, or not. */
export function useDecideReward() {
  return useRewardsMutation(async (api, { id, approve }: { id: string; approve: boolean }, today) =>
    unwrap(
      await api.POST("/api/rewards/wins/{id}", {
        params: { path: { id }, query: { today } },
        body: { approve },
      }),
    ),
  );
}

export function useGiveReward() {
  return useRewardsMutation(async (api, id: string) =>
    unwrap(await api.POST("/api/rewards/wins/{id}/given", { params: { path: { id } } })),
  );
}

/** Take back what was won, and its money. */
export function useTakeBackReward() {
  return useRewardsMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/rewards/wins/{id}", { params: { path: { id } } })),
  );
}

export function useAddPocketEntry() {
  return useRewardsMutation(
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
  return useRewardsMutation(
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
