import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";
import { useApi, useSession } from "../provider";
import { type FolderSource, mailListing } from "./folder-browser";

export type Mailbox = Schemas["Mailbox"];
export type Mailboxes = Schemas["Mailboxes"];
export type MailboxMessage = Schemas["MailboxMessage"];
export type MailMonitor = Schemas["Monitor"];
export type UpdateMailbox = Schemas["UpdateMailbox"];

const mailboxKeys = { all: (hid: string | null) => ["mailboxes", hid] as const };

/** Monitor filters are comma-separated words; this splits them for display. */
export function filterWords(list: string): string[] {
  return list
    .split(",")
    .map((w) => w.trim())
    .filter(Boolean);
}

/**
 * The member's email addresses (each the mail of a connected account) and the kinds they can
 * monitor. `live` refreshes it while a check runs.
 */
export function useMailboxes(live = false) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: mailboxKeys.all(hid),
    queryFn: async () => unwrap(await api.GET("/api/mailboxes")),
    refetchInterval: live ? 3000 : false,
  });
}

/** What was picked up from an address; `checkedAt` (its last check) reloads it after a check. */
export function useMailboxMessages(id: string | null, checkedAt: string | null = null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...mailboxKeys.all(hid), id, "messages", checkedAt],
    queryFn: async () =>
      unwrap(await api.GET("/api/mailboxes/{id}/messages", { params: { path: { id: id ?? "" } } })),
    enabled: !!id,
  });
}

/** Change an address; its new state shows at once, before the list reloads. */
export function useUpdateMailbox() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (arg: { id: string; body: UpdateMailbox }) =>
      unwrap(
        await api.PATCH("/api/mailboxes/{id}", {
          params: { path: { id: arg.id } },
          body: arg.body,
        }),
      ),
    onSuccess: (m) => {
      qc.setQueryData<Mailboxes>(mailboxKeys.all(hid), (old) =>
        old ? { ...old, mailboxes: old.mailboxes.map((x) => (x.id === m.id ? m : x)) } : old,
      );
      void qc.invalidateQueries({ queryKey: mailboxKeys.all(hid) });
    },
  });
}

/** The folders of an address, asked from its mail server. */
export function useMailboxFolders(id: string): FolderSource {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMemo(() => {
    // The server answers every folder at once: ask again only on a later visit.
    const all = () =>
      qc.fetchQuery({
        queryKey: [...mailboxKeys.all(hid), id, "folders"],
        staleTime: 30_000,
        queryFn: async () =>
          unwrap(await api.GET("/api/mailboxes/{id}/folders", { params: { path: { id } } })),
      });
    return {
      list: async (path) => mailListing(await all(), path),
      start: async (value) => {
        const folders = await all();
        const at = folders.find((f) => f.path === value.trim());
        return { listing: mailListing(folders, at?.parent ?? ""), selected: at?.path ?? null };
      },
    };
  }, [api, qc, hid, id]);
}
