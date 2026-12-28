import { type Schemas, unwrap } from "@homy/api-client";
import {
  keepPreviousData,
  type QueryClient,
  useMutation,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { useApi, useSession } from "../provider";

export type Account = Schemas["Account"];
export type Transaction = Schemas["Transaction"];
export type Category = Schemas["Category"];
export type CategoryRule = Schemas["CategoryRule"];
export type ImportResult = Schemas["ImportResult"];
export type AccountBalance = Schemas["AccountBalance"];
export const accountKinds = [
  "checking",
  "savings",
  "credit_card",
  "cash",
  "investment",
  "loan",
] as const;
export type AccountKind = (typeof accountKinds)[number];

export interface TransactionFilters {
  account_id?: string;
  category_id?: string;
  uncategorized?: boolean;
  q?: string;
  from?: string;
  to?: string;
  limit?: number;
}

/** Display name of a category: translated for untouched defaults, as typed otherwise. */
export function categoryName(c: Pick<Category, "key" | "name">, t: (k: string) => string) {
  return c.key ? t(`categories.${c.key}`) : c.name;
}

/** Money data feeds accounts, transactions, budgets and subscription suggestions. */
function invalidateMoney(qc: QueryClient, hid: string | null) {
  for (const k of ["accounts", "transactions", "categories", "budget", "subscriptions"]) {
    void qc.invalidateQueries({ queryKey: [k, hid] });
  }
}

function useMoneyMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSuccess: () => invalidateMoney(qc, hid),
  });
}

export function useAccounts() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["accounts", hid],
    queryFn: async () => unwrap(await api.GET("/api/accounts")),
  });
}

export function useCreateAccount() {
  return useMoneyMutation(async (api, body: Schemas["NewAccount"]) =>
    unwrap(await api.POST("/api/accounts", { body })),
  );
}

export function useUpdateAccount() {
  return useMoneyMutation(async (api, { id, ...body }: Schemas["UpdateAccount"] & { id: string }) =>
    unwrap(await api.PATCH("/api/accounts/{id}", { params: { path: { id } }, body })),
  );
}

export function useDeleteAccount() {
  return useMoneyMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/accounts/{id}", { params: { path: { id } } })),
  );
}

/** The balances recorded for an account, latest first. */
export function useAccountBalances(accountId: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["accounts", hid, "balances", accountId],
    enabled: accountId !== null,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/accounts/{id}/balances", {
          params: { path: { id: accountId ?? "" } },
        }),
      ),
  });
}

/** Enter an account's balance on a day (for accounts without statements). */
export function useAddBalance() {
  return useMoneyMutation(
    async (api, { accountId, ...body }: Schemas["NewBalance"] & { accountId: string }) =>
      unwrap(
        await api.POST("/api/accounts/{id}/balances", {
          params: { path: { id: accountId } },
          body,
        }),
      ),
  );
}

export function useDeleteBalance() {
  return useMoneyMutation(async (api, { accountId, id }: { accountId: string; id: string }) =>
    unwrap(
      await api.DELETE("/api/accounts/{id}/balances/{balance_id}", {
        params: { path: { id: accountId, balance_id: id } },
      }),
    ),
  );
}

/**
 * What the accounts hold per currency, from their stated balances (archived accounts and loans'
 * debts included as they are signed). Accounts without a balance are counted in `unknown`.
 */
export function balanceTotals(accounts: readonly Account[]): {
  totals: [currency: string, minor: number][];
  unknown: number;
} {
  const sums = new Map<string, number>();
  let unknown = 0;
  for (const a of accounts) {
    if (a.archived) continue;
    if (a.balance_minor === null || a.balance_minor === undefined) {
      unknown += 1;
      continue;
    }
    sums.set(a.currency, (sums.get(a.currency) ?? 0) + a.balance_minor);
  }
  return { totals: [...sums.entries()], unknown };
}

/** Upload a camt / OFX / CSV statement into an account. */
export function useImportStatement() {
  return useMoneyMutation(
    async (
      api,
      { accountId, file, filename }: { accountId: string; file: Blob; filename: string },
    ) => {
      const form = new FormData();
      form.append("file", file, filename);
      return unwrap(
        await api.POST("/api/accounts/{id}/import", {
          params: { path: { id: accountId } },
          // biome-ignore lint/suspicious/noExplicitAny: multipart body is sent as FormData
          body: form as any,
          bodySerializer: (b) => b as unknown as FormData,
        }),
      );
    },
  );
}

export function useTransactions(filters: TransactionFilters, poll = false) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const query = Object.fromEntries(
    Object.entries(filters).filter(([, v]) => v !== undefined && v !== "" && v !== false),
  ) as TransactionFilters;
  return useQuery({
    queryKey: ["transactions", hid, query],
    queryFn: async () => unwrap(await api.GET("/api/transactions", { params: { query } })),
    placeholderData: keepPreviousData,
    refetchInterval: poll ? 3000 : false,
  });
}

/** One transaction, e.g. to open it from a link. */
export function useTransaction(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["transactions", hid, "one", id],
    enabled: !!id,
    queryFn: async () =>
      unwrap(await api.GET("/api/transactions/{id}", { params: { path: { id: id ?? "" } } })),
  });
}

export function useCreateTransaction() {
  return useMoneyMutation(async (api, body: Schemas["NewTransaction"]) =>
    unwrap(await api.POST("/api/transactions", { body })),
  );
}

export function useUpdateTransaction() {
  return useMoneyMutation(
    async (api, { id, ...body }: Schemas["UpdateTransaction"] & { id: string }) =>
      unwrap(await api.PATCH("/api/transactions/{id}", { params: { path: { id } }, body })),
  );
}

export function useDeleteTransaction() {
  return useMoneyMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/transactions/{id}", { params: { path: { id } } })),
  );
}

/** Queue AI categorisation for uncategorised transactions. */
export function useCategorize() {
  return useMoneyMutation(async (api, _: undefined) =>
    unwrap(await api.POST("/api/transactions/categorize")),
  );
}

export function useCategories() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["categories", hid],
    queryFn: async () => unwrap(await api.GET("/api/categories")),
    staleTime: 60_000,
  });
}

export function useCreateCategory() {
  return useMoneyMutation(async (api, body: Schemas["NewCategory"]) =>
    unwrap(await api.POST("/api/categories", { body })),
  );
}

export function useUpdateCategory() {
  return useMoneyMutation(
    async (api, { id, ...body }: Schemas["UpdateCategory"] & { id: string }) =>
      unwrap(await api.PATCH("/api/categories/{id}", { params: { path: { id } }, body })),
  );
}

export function useDeleteCategory() {
  return useMoneyMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/categories/{id}", { params: { path: { id } } })),
  );
}

export function useCategoryRules() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["categories", hid, "rules"],
    queryFn: async () => unwrap(await api.GET("/api/category-rules")),
  });
}

export function useDeleteCategoryRule() {
  return useMoneyMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/category-rules/{id}", { params: { path: { id } } })),
  );
}
