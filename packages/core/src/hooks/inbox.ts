import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";
import type { GuestAnswer } from "../apps/calendar";
import { type DocumentKind, documentKinds } from "../apps/documents";
import { PHOTO_TYPES } from "../apps/photos";
import { currencyDigits } from "../format";
import { useApi, useSession } from "../provider";
import { useIsGuest } from "./members";

export type InboxItem = Schemas["InboxItem"];
export type Extraction = Schemas["Extraction"];
export type InboxEntry = Schemas["InboxEntry"];
export type InboxKind = InboxEntry["thing"]["kind"];
export type ChildLink = Schemas["PendingLink"];
export type MailInvitation = Schemas["MailInvitation"];
export type WaitingEntry = Schemas["WaitingEntry"];
export type InboxEdits = Schemas["FileRequest"];
export type InboxMissing = Schemas["Missing"];
export type InboxPlace = "document" | "invoice" | "photo";

const inboxKeys = {
  all: (hid: string | null) => ["inbox", hid] as const,
  feed: (hid: string | null) => ["inbox", hid, "feed"] as const,
  settings: (hid: string | null) => ["inbox-settings", hid] as const,
  file: (hid: string | null, id: string) => ["inbox-file", hid, id] as const,
};

/** Everything that waits for me, the latest first, and what Homy accepted by itself. */
export function useInboxFeed() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const guest = useIsGuest();
  return useQuery({
    queryKey: inboxKeys.feed(hid),
    // Guests have no Inbox.
    enabled: !guest,
    queryFn: async () => unwrap(await api.GET("/api/inbox/feed")),
    // Keep polling while something is being read.
    refetchInterval: (q) => ((q.state.data?.processing ?? 0) > 0 ? 2500 : 30_000),
  });
}

/** Entries that need an answer: all but the files still being read. */
export function useInboxWaiting(): InboxEntry[] {
  const entries = useInboxFeed().data?.entries;
  return useMemo(
    () =>
      (entries ?? []).filter(
        (e) => e.thing.kind !== "document" || e.thing.item.status !== "processing",
      ),
    [entries],
  );
}

/** From which confidence my documents are accepted without me. */
export function useInboxSettings() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: inboxKeys.settings(hid),
    queryFn: async () => unwrap(await api.GET("/api/inbox/settings")),
  });
}

export function useSetInboxSettings() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (body: Schemas["InboxSettings"]) =>
      unwrap(await api.PUT("/api/inbox/settings", { body })),
    onSuccess: (saved) => qc.setQueryData(inboxKeys.settings(hid), saved),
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

function useInboxMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: inboxKeys.all(hid) });
      void qc.invalidateQueries({ queryKey: ["documents", hid] });
      void qc.invalidateQueries({ queryKey: ["invoices", hid] });
      void qc.invalidateQueries({ queryKey: ["photos", hid] });
    },
  });
}

function useInvitationMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSettled: () => {
      void qc.invalidateQueries({ queryKey: ["calendar", hid] });
      return qc.invalidateQueries({ queryKey: inboxKeys.all(hid) });
    },
  });
}

/** Answer an invitation that came by email; the result says whether the organizer was told. */
export function useAnswerMailInvitation() {
  return useInvitationMutation(async (api, { id, answer }: { id: string; answer: GuestAnswer }) =>
    unwrap(
      await api.POST("/api/inbox/invitations/{id}/answer", {
        params: { path: { id } },
        body: { answer },
      }),
    ),
  );
}

/** The organizer cancelled an event I had added: take it out of my calendar, or keep it. */
export function useAnswerCancelled() {
  return useInvitationMutation(async (api, { id, remove }: { id: string; remove: boolean }) =>
    unwrap(
      await api.POST("/api/inbox/invitations/{id}/cancelled", {
        params: { path: { id } },
        body: { remove },
      }),
    ),
  );
}

/** "Got it": these notices leave my Inbox. */
export function useReadNotices() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (ids: string[]) =>
      unwrap(await api.POST("/api/inbox/notices/read", { body: { ids } })),
    onSettled: () => qc.invalidateQueries({ queryKey: inboxKeys.all(hid) }),
  });
}

/** Let a link a child made work (`approve`), or refuse it. */
export function useDecideChildLink() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({
      of,
      id,
      approve,
    }: Pick<ChildLink, "of" | "id"> & { approve: boolean }) => {
      const answer = { params: { path: { id } }, body: { approve } };
      if (of === "calendar") unwrap(await api.POST("/api/calendar-shares/{id}/decision", answer));
      else if (of === "contacts")
        unwrap(await api.POST("/api/contact-shares/{id}/decision", answer));
      else if (of === "todo") unwrap(await api.POST("/api/todo-shares/{id}/decision", answer));
      else unwrap(await api.POST("/api/files/shares/{id}/decision", answer));
    },
    onSettled: () => {
      for (const key of [
        ["households", hid, "files-shares"],
        ["calendar", hid],
        ["contacts", hid],
        ["todo", hid],
      ])
        void qc.invalidateQueries({ queryKey: key });
      return qc.invalidateQueries({ queryKey: inboxKeys.all(hid) });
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

/** Accept a file: it goes where the member says, else where it belongs. */
export function useAcceptInboxItem() {
  return useInboxMutation(async (api, { id, ...body }: InboxEdits & { id: string }) =>
    unwrap(await api.POST("/api/inbox/{id}/file", { params: { path: { id } }, body })),
  );
}

/** Keep what I changed on a file, for when it is accepted. */
export function useEditInboxItem() {
  return useInboxMutation(async (api, { id, ...body }: InboxEdits & { id: string }) =>
    unwrap(await api.PATCH("/api/inbox/{id}", { params: { path: { id } }, body })),
  );
}

export function useRetryInboxItem() {
  return useInboxMutation(async (api, id: string) =>
    unwrap(await api.POST("/api/inbox/{id}/retry", { params: { path: { id } } })),
  );
}

/** Reject a file: it is deleted for good. */
export function useRejectInboxItem() {
  return useInboxMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/inbox/{id}", { params: { path: { id } } })),
  );
}

/** What is known of a file: what the member changed, else what Homy read. */
export interface InboxDetails {
  title: string;
  kind: DocumentKind | "photo";
  date: string;
  tags: string[];
  payee: string;
  /** In minor units; `null` when unknown. */
  amountMinor: number | null;
  currency: string;
  dueDate: string;
  reference: string;
  iban: string;
}

export function inboxDetails(
  item: Pick<InboxItem, "extraction" | "edits"> & { mime?: string },
): InboxDetails {
  const x = item.extraction;
  const e = item.edits;
  const m = x?.money;
  const currency = e?.currency || m?.currency || "CHF";
  const read = m?.amount ? Math.round(m.amount * 10 ** currencyDigits(currency)) : null;
  // A picture that nobody could read is taken for a photo, as the server does.
  const picture = (PHOTO_TYPES as readonly string[]).includes(item.mime ?? "");
  const kind = e?.kind || x?.kind || (picture ? "photo" : "");
  const known = kind === "photo" || (documentKinds as readonly string[]).includes(kind);
  return {
    title: e?.title ?? x?.title?.trim() ?? "",
    kind: known ? (kind as InboxDetails["kind"]) : "other",
    date: e?.doc_date ?? x?.date ?? "",
    tags: e?.tags ?? x?.tags ?? [],
    payee: e?.payee ?? m?.payee ?? "",
    amountMinor: e?.amount_minor ?? read,
    currency,
    dueDate: e?.due_date ?? m?.due_date ?? "",
    reference: e?.reference ?? m?.reference ?? "",
    iban: e?.iban ?? m?.iban ?? "",
  };
}

/** The best human label for a file: its title, else the file name. */
export function inboxTitle(item: InboxItem): string {
  return inboxDetails(item).title || item.filename;
}

/**
 * Where an accepted file goes when the member doesn't say, as the server decides it: a bill that can
 * be paid to the bills, a photo to Photos, the rest to Documents. `null` when that app is off.
 */
export function inboxPlace(
  d: Pick<InboxDetails, "kind" | "payee" | "amountMinor">,
  image: boolean,
  on: { money: boolean; photos: boolean; documents: boolean },
): InboxPlace | null {
  if (d.kind === "invoice" && d.amountMinor && d.payee.trim() && on.money) return "invoice";
  if (d.kind === "photo" && image && on.photos) return "photo";
  return on.documents ? "document" : null;
}
