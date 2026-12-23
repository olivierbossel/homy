import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import { useAppEnabled } from "./index";

export type Merchant = Schemas["Merchant"];
export type MerchantDetail = Schemas["MerchantDetail"];
export type UpdateMerchant = Schemas["UpdateMerchant"];

/** Companies the member pays, most spent over the last 12 months first. */
export function useMerchants(q = "") {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("money");
  return useQuery({
    queryKey: ["merchants", hid, "list", q],
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/merchants", { params: { query: { q: q || undefined } } })),
    placeholderData: keepPreviousData,
  });
}

export function useMerchant(id: string | undefined) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: ["merchants", hid, "one", id],
    enabled: !!id,
    queryFn: async () =>
      unwrap(await api.GET("/api/merchants/{id}", { params: { path: { id: id ?? "" } } })),
  });
}

/** A company's changes touch its transactions and bills too. */
function useRefresh() {
  const qc = useQueryClient();
  return () => {
    for (const key of ["merchants", "transactions", "accounts", "invoices", "budget"])
      qc.invalidateQueries({ queryKey: [key] });
  };
}

export function useUpdateMerchant() {
  const api = useApi();
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ id, ...body }: UpdateMerchant & { id: string }) =>
      unwrap(await api.PATCH("/api/merchants/{id}", { params: { path: { id } }, body })),
    onSuccess: refresh,
  });
}

export function useMergeMerchant() {
  const api = useApi();
  const refresh = useRefresh();
  return useMutation({
    mutationFn: async ({ id, into }: { id: string; into: string }) =>
      unwrap(
        await api.POST("/api/merchants/{id}/merge", {
          params: { path: { id } },
          body: { into },
        }),
      ),
    onSuccess: refresh,
  });
}
