import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";
import { useIsGuest } from "./members";

export type InboxItem = Schemas["InboxItem"];
export type Extraction = Schemas["Extraction"];
export type InboxStatus =
  "open" | "all" | "processing" | "review" | "filed" | "dismissed" | "failed";

const inboxKeys = {
  all: (hid: string | null) => ["inbox", hid] as const,
  list: (hid: string | null, status: InboxStatus) => ["inbox", hid, "list", status] as const,
  file: (hid: string | null, id: string) => ["inbox", hid, "file", id] as const,
};

export function useInbox(status: InboxStatus = "open") {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const guest = useIsGuest();
  return useQuery({
    queryKey: inboxKeys.list(hid, status),
    // Guests have no Inbox.
    enabled: !guest,
    queryFn: async () => unwrap(await api.GET("/api/inbox", { params: { query: { status } } })),
    // Keep polling while something is being read.
    refetchInterval: (q) => ((q.state.data?.counts.processing ?? 0) > 0 ? 2500 : 30_000),
  });
}

export function useInboxFile(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: inboxKeys.file(hid, id ?? ""),
    enabled: !!id,
    staleTime: Number.POSITIVE_INFINITY,
    queryFn: async () => {
      const r = await api.GET("/api/inbox/{id}/file", {
        params: { path: { id: id ?? "" } },
        parseAs: "blob",
      });
      return unwrap(r) as unknown as Blob;
    },
  });
}

function useInboxMutation<T>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<unknown>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: inboxKeys.all(hid) });
      void qc.invalidateQueries({ queryKey: ["documents", hid] });
      void qc.invalidateQueries({ queryKey: ["invoices", hid] });
    },
  });
}

/** Send a file (photo, PDF…) to the inbox. */
export function useSendToInbox() {
  return useInboxMutation(async (api, input: { file: Blob; filename: string; note?: string }) => {
    const form = new FormData();
    form.append("file", input.file, input.filename);
    if (input.note) form.append("note", input.note);
    return unwrap(
      await api.POST("/api/inbox", {
        // biome-ignore lint/suspicious/noExplicitAny: multipart body is sent as FormData
        body: form as any,
        bodySerializer: (b) => b as unknown as FormData,
      }),
    );
  });
}

export function useFileInboxItem() {
  return useInboxMutation(async (api, { id, ...body }: Schemas["FileRequest"] & { id: string }) =>
    unwrap(await api.POST("/api/inbox/{id}/file", { params: { path: { id } }, body })),
  );
}

export function useDismissInboxItem() {
  return useInboxMutation(async (api, id: string) =>
    unwrap(await api.POST("/api/inbox/{id}/dismiss", { params: { path: { id } } })),
  );
}

export function useRetryInboxItem() {
  return useInboxMutation(async (api, id: string) =>
    unwrap(await api.POST("/api/inbox/{id}/retry", { params: { path: { id } } })),
  );
}

export function useDeleteInboxItem() {
  return useInboxMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/inbox/{id}", { params: { path: { id } } })),
  );
}

/** The best human label for an item: extracted title, else the file name. */
export function inboxTitle(item: InboxItem): string {
  return item.extraction?.title?.trim() || item.filename;
}

export interface MoneyFields {
  payee: string;
  amount: number;
  currency: string;
  due_date: string;
  reference: string;
  iban: string;
}

/** The money part of an extraction with every field present. */
export function extractionMoney(x: Extraction | null | undefined): MoneyFields {
  const m = x?.money;
  return {
    payee: m?.payee ?? "",
    amount: m?.amount ?? 0,
    currency: m?.currency || "CHF",
    due_date: m?.due_date ?? "",
    reference: m?.reference ?? "",
    iban: m?.iban ?? "",
  };
}
