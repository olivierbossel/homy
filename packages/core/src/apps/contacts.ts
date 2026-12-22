import { type Schemas, unwrap } from "@homy/api-client";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { isoDay } from "../format";
import { useApi, useSession } from "../provider";

export type Contact = Schemas["Contact"];
export type NewContact = Schemas["NewContact"];
export type UpdateContact = Schemas["UpdateContact"];
export type ContactActivity = Schemas["ContactActivity"];

/** Year Homy (and Apple) use for birthdays without a year. */
export const NO_BIRTH_YEAR = 1604;

/** Up to two initials for an avatar. */
export function initials(name: string): string {
  const words = name
    .replace(/^(dr|dre|prof|me|mme|m)\.?\s+/i, "")
    .split(/\s+/)
    .filter((w) => /\p{L}/u.test(w));
  const first = words[0]?.[0] ?? name[0] ?? "?";
  const last = words.length > 1 ? (words[words.length - 1]?.[0] ?? "") : "";
  return (first + last).toUpperCase();
}

/** Letter a contact is filed under (accents folded, `#` for anything else). */
export function indexLetter(name: string): string {
  const c = name
    .replace(/^(dr|dre|prof|me|mme)\.?\s+/i, "")
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .charAt(0)
    .toUpperCase();
  return /[A-Z]/.test(c) ? c : "#";
}

export const contactKeys = {
  all: (hid: string | null) => ["contacts", hid] as const,
};

export function useContacts(q: string, favorite = false) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const query = { ...(q.trim() ? { q: q.trim() } : {}), ...(favorite ? { favorite } : {}) };
  return useQuery({
    queryKey: [...contactKeys.all(hid), "list", query],
    queryFn: async () => unwrap(await api.GET("/api/contacts", { params: { query } })),
    placeholderData: keepPreviousData,
  });
}

export function useContact(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...contactKeys.all(hid), "one", id],
    queryFn: async () =>
      unwrap(await api.GET("/api/contacts/{id}", { params: { path: { id: id ?? "" } } })),
    enabled: !!id,
  });
}

export function useContactActivity(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const today = isoDay();
  return useQuery({
    queryKey: [...contactKeys.all(hid), "activity", id, today],
    queryFn: async () =>
      unwrap(
        await api.GET("/api/contacts/{id}/activity", {
          params: { path: { id: id ?? "" }, query: { today } },
        }),
      ),
    enabled: !!id,
  });
}

function useContactMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: contactKeys.all(hid) });
      // Birthdays show on the calendar.
      qc.invalidateQueries({ queryKey: ["calendar", hid] });
    },
  });
}

export function useCreateContact() {
  return useContactMutation(async (api, body: NewContact) =>
    unwrap(await api.POST("/api/contacts", { body })),
  );
}

export function useUpdateContact() {
  return useContactMutation(async (api, { id, ...body }: UpdateContact & { id: string }) =>
    unwrap(await api.PATCH("/api/contacts/{id}", { params: { path: { id } }, body })),
  );
}

export function useDeleteContact() {
  return useContactMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/contacts/{id}", { params: { path: { id } } })),
  );
}

export function useImportVcard() {
  return useContactMutation(async (api, { file, filename }: { file: Blob; filename: string }) => {
    const form = new FormData();
    form.append("file", file, filename);
    return unwrap(
      await api.POST("/api/contacts/import", {
        // biome-ignore lint/suspicious/noExplicitAny: multipart body is sent as FormData
        body: form as any,
        bodySerializer: (b) => b as unknown as FormData,
      }),
    );
  });
}

/** Fetch the address book as vCard text. */
export function useExportVcard() {
  const api = useApi();
  return useMutation({
    mutationFn: async () => {
      const { data, response } = await api.GET("/api/contacts/export.vcf", { parseAs: "text" });
      if (!response.ok || typeof data !== "string") throw new Error(`HTTP ${response.status}`);
      return data;
    },
  });
}
