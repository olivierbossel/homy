import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { isoDay } from "../format";
import { useApi, useSession } from "../provider";
import { useAppEnabled } from "./index";

export type Invoice = Schemas["Invoice"];
export type InvoiceStatus = "open" | "paid" | "cancelled" | "all";

const invoiceKeys = {
  all: (hid: string | null) => ["invoices", hid] as const,
  list: (hid: string | null, status: InvoiceStatus, q: string) =>
    ["invoices", hid, "list", status, q] as const,
  summary: (hid: string | null, today: string) => ["invoices", hid, "summary", today] as const,
};

export function useInvoices(status: InvoiceStatus = "open", q = "") {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: invoiceKeys.list(hid, status, q),
    queryFn: async () =>
      unwrap(await api.GET("/api/invoices", { params: { query: { status, q: q || undefined } } })),
    placeholderData: keepPreviousData,
  });
}

/** One bill, e.g. to open it from a link. */
export function useInvoice(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...invoiceKeys.all(hid), "one", id],
    enabled: !!id,
    queryFn: async () =>
      unwrap(await api.GET("/api/invoices/{id}", { params: { path: { id: id ?? "" } } })),
  });
}

/** Open totals, overdue / due-soon counts and the next bills, relative to the local day. */
export function useInvoiceSummary() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const today = isoDay();
  const on = useAppEnabled("invoices");
  return useQuery({
    queryKey: invoiceKeys.summary(hid, today),
    enabled: on,
    queryFn: async () =>
      unwrap(await api.GET("/api/invoices/summary", { params: { query: { today } } })),
  });
}

function useInvoiceMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: invoiceKeys.all(hid) });
      qc.invalidateQueries({ queryKey: ["calendar", hid] });
    },
  });
}

export function useCreateInvoice() {
  return useInvoiceMutation(async (api, body: Schemas["NewInvoice"]) =>
    unwrap(await api.POST("/api/invoices", { body })),
  );
}

export function useUpdateInvoice() {
  return useInvoiceMutation(
    async (api, { id, ...body }: Schemas["UpdateInvoice"] & { id: string }) =>
      unwrap(await api.PATCH("/api/invoices/{id}", { params: { path: { id } }, body })),
  );
}

export function usePayInvoice() {
  return useInvoiceMutation(async (api, { id, paid_on }: { id: string; paid_on?: string }) =>
    unwrap(
      await api.POST("/api/invoices/{id}/pay", {
        params: { path: { id } },
        body: { paid_on: paid_on ?? null },
      }),
    ),
  );
}

export function useReopenInvoice() {
  return useInvoiceMutation(async (api, id: string) =>
    unwrap(await api.POST("/api/invoices/{id}/reopen", { params: { path: { id } } })),
  );
}

export function useDeleteInvoice() {
  return useInvoiceMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/invoices/{id}", { params: { path: { id } } })),
  );
}
