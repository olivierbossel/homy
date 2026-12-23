import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";

export type Mailbox = Schemas["Mailbox"];
export type Mailboxes = Schemas["Mailboxes"];
export type MailboxMessage = Schemas["MailboxMessage"];
export type MailMonitor = Schemas["Monitor"];
export type NewMailbox = Schemas["NewMailbox"];
export type UpdateMailbox = Schemas["UpdateMailbox"];
export type MailProvider = "google" | "microsoft";
export type MailSignIn = Schemas["MailSignIn"];

const mailboxKeys = { all: (hid: string | null) => ["mailboxes", hid] as const };

/** IMAP servers of common providers, by the domain of the address. */
export const MAIL_PRESETS: {
  domains: string[];
  host: string;
  port: number;
  appPassword: boolean;
}[] = [
  {
    domains: ["gmail.com", "googlemail.com"],
    host: "imap.gmail.com",
    port: 993,
    appPassword: true,
  },
  {
    domains: ["outlook.com", "hotmail.com", "live.com", "msn.com", "hotmail.ch", "outlook.fr"],
    host: "outlook.office365.com",
    port: 993,
    appPassword: true,
  },
  {
    domains: ["icloud.com", "me.com", "mac.com"],
    host: "imap.mail.me.com",
    port: 993,
    appPassword: true,
  },
  { domains: ["yahoo.com", "yahoo.fr"], host: "imap.mail.yahoo.com", port: 993, appPassword: true },
  {
    domains: ["ik.me", "infomaniak.com", "ikmail.com"],
    host: "mail.infomaniak.com",
    port: 993,
    appPassword: false,
  },
  { domains: ["bluewin.ch"], host: "imaps.bluewin.ch", port: 993, appPassword: false },
  { domains: ["gmx.ch", "gmx.net", "gmx.de"], host: "imap.gmx.net", port: 993, appPassword: false },
  {
    domains: ["proton.me", "protonmail.com", "pm.me"],
    host: "127.0.0.1",
    port: 1143,
    appPassword: true,
  },
];

/** The preset for an address, if its domain is known. */
export function mailPreset(address: string) {
  const domain = address.trim().toLowerCase().split("@")[1] ?? "";
  return MAIL_PRESETS.find((p) => p.domains.includes(domain));
}

/** Monitor filters are comma-separated words; this splits them for display. */
export function filterWords(list: string): string[] {
  return list
    .split(",")
    .map((w) => w.trim())
    .filter(Boolean);
}

/** The member's email addresses. Refreshed while a Google or Microsoft sign-in is open. */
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

function useMailboxMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSuccess: () => qc.invalidateQueries({ queryKey: mailboxKeys.all(hid) }),
  });
}

export function useCreateMailbox() {
  return useMailboxMutation(async (api, body: NewMailbox) =>
    unwrap(await api.POST("/api/mailboxes", { body })),
  );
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

export function useDeleteMailbox() {
  return useMailboxMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/mailboxes/{id}", { params: { path: { id } } })),
  );
}

export function useCheckMailbox() {
  return useMailboxMutation(async (api, id: string) =>
    unwrap(await api.POST("/api/mailboxes/{id}/check", { params: { path: { id } } })),
  );
}

/** Start Google or Microsoft sign-in; returns the page to open. */
export function useStartMailSignIn() {
  return useMailboxMutation(
    async (api, arg: { provider: MailProvider; body: Schemas["StartSignIn"] }) =>
      unwrap(
        await api.POST("/api/mailboxes/oauth/{provider}", {
          params: { path: { provider: arg.provider } },
          body: arg.body,
        }),
      ),
  );
}

/** Installation admins: the Google and Microsoft clients for email sign-in. */
export function useMailSignIn() {
  const api = useApi();
  return useQuery({
    queryKey: ["instance", "mail-sign-in"],
    queryFn: async () => unwrap(await api.GET("/api/instance/mail-sign-in")),
  });
}

export function useSetMailSignIn() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (arg: { provider: MailProvider; body: Schemas["SetOAuthClient"] }) =>
      unwrap(
        await api.PUT("/api/instance/mail-sign-in/{provider}", {
          params: { path: { provider: arg.provider } },
          body: arg.body,
        }),
      ),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["instance", "mail-sign-in"] }),
  });
}

export function useRemoveMailSignIn() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (provider: MailProvider) =>
      unwrap(
        await api.DELETE("/api/instance/mail-sign-in/{provider}", {
          params: { path: { provider } },
        }),
      ),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["instance", "mail-sign-in"] }),
  });
}
