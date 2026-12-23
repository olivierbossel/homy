import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useApi, useSession } from "../provider";

export type Connection = Schemas["Connection"];
export type OfferedProvider = Schemas["OfferedProvider"];
export type ConnectionService = Schemas["Service"];
export type MailAccess = Schemas["MailAccess"];
export type ConnectionServers = Schemas["Servers"];
export type NewConnection = Schemas["NewConnection"];
export type UpdateConnection = Schemas["UpdateConnection"];
export type ConnectionSettings = Schemas["ConnectionSettings"];
export type ProviderSetting = Schemas["ProviderSetting"];
export type RemoteAddressBook = Schemas["RemoteAddressBook"];

export const MAIL_ACCESS: MailAccess[] = ["none", "read", "draft", "send"];

const keys = {
  all: (hid: string | null) => ["connections", hid] as const,
  admin: ["instance", "connections"] as const,
};

/** Everything a connection change touches: the accounts, Email and Calendar. */
function useInvalidate() {
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return () => {
    void qc.invalidateQueries({ queryKey: keys.all(hid) });
    void qc.invalidateQueries({ queryKey: ["mailboxes", hid] });
    void qc.invalidateQueries({ queryKey: ["calendar", hid] });
    void qc.invalidateQueries({ queryKey: ["contacts", hid] });
  };
}

/** My connected accounts. `live` refreshes them while a sign-in is open in another window. */
export function useConnections(live = false) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: keys.all(hid),
    queryFn: async () => unwrap(await api.GET("/api/connections")),
    refetchInterval: live ? 3000 : false,
  });
}

/** The providers I can connect, and for which services. */
export function useConnectionProviders() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...keys.all(hid), "providers"],
    queryFn: async () => unwrap(await api.GET("/api/connections/providers")),
  });
}

function useConnectionMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const invalidate = useInvalidate();
  return useMutation({ mutationFn: (arg: T) => fn(api, arg), onSuccess: invalidate });
}

/** Connect an account with a password (a preset or any server). */
export function useCreateConnection() {
  return useConnectionMutation(async (api, body: NewConnection) =>
    unwrap(await api.POST("/api/connections", { body })),
  );
}

export function useUpdateConnection() {
  return useConnectionMutation(async (api, arg: { id: string; body: UpdateConnection }) =>
    unwrap(
      await api.PATCH("/api/connections/{id}", {
        params: { path: { id: arg.id } },
        body: arg.body,
      }),
    ),
  );
}

export function useDeleteConnection() {
  return useConnectionMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/connections/{id}", { params: { path: { id } } })),
  );
}

/** Read the account's mail and sync its calendars now. */
export function useCheckConnection() {
  return useConnectionMutation(async (api, id: string) =>
    unwrap(await api.POST("/api/connections/{id}/check", { params: { path: { id } } })),
  );
}

/** The address books of one of my accounts with contacts on, and which are in Homy. */
export function useRemoteAddressBooks(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...keys.all(hid), "address-books", id],
    enabled: !!id,
    retry: false,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/connections/{id}/address-books", {
          params: { path: { id: id ?? "" } },
        }),
      ),
  });
}

/** Add one of the account's address books to Homy, in a space (mine by default). */
export function useAddRemoteAddressBook() {
  return useConnectionMutation(
    async (api, arg: { id: string; body: Schemas["AddRemoteAddressBook"] }) =>
      unwrap(
        await api.POST("/api/connections/{id}/address-books", {
          params: { path: { id: arg.id } },
          body: arg.body,
        }),
      ),
  );
}

/** Start Google or Microsoft sign-in; returns the page to open. */
export function useStartConnectionSignIn() {
  return useConnectionMutation(
    async (api, arg: { provider: string; body: Schemas["ConnectionSignIn"] }) =>
      unwrap(
        await api.POST("/api/connections/oauth/{provider}", {
          params: { path: { provider: arg.provider } },
          body: arg.body,
        }),
      ),
  );
}

/** Nextcloud: start the login flow, then poll until the member approved Homy (`null` meanwhile). */
export function useStartNextcloud() {
  return useConnectionMutation(async (api, body: Schemas["StartNextcloud"]) =>
    unwrap(await api.POST("/api/connections/nextcloud", { body })),
  );
}

export function usePollNextcloud() {
  const api = useApi();
  const invalidate = useInvalidate();
  return useMutation({
    mutationFn: async (flow: string): Promise<Connection | null> => {
      const r = await api.POST("/api/connections/nextcloud/{flow}", {
        params: { path: { flow } },
      });
      if (r.response.status === 202) return null;
      return unwrap(r) as Connection;
    },
    onSuccess: (c) => {
      if (c) invalidate();
    },
  });
}

// ---------------------------------------------------------------- installation admins

/** Installation admins: providers on/off and the Google and Microsoft clients. */
export function useConnectionSettings() {
  const api = useApi();
  return useQuery({
    queryKey: keys.admin,
    queryFn: async () => unwrap(await api.GET("/api/instance/connections")),
  });
}

function useAdminMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: keys.admin });
      void qc.invalidateQueries({ queryKey: ["connections"] });
      void qc.invalidateQueries({ queryKey: ["mailboxes"] });
    },
  });
}

export function useSetConnectionProvider() {
  return useAdminMutation(async (api, arg: { provider: string; body: Schemas["SetProvider"] }) =>
    unwrap(
      await api.PUT("/api/instance/connections/{provider}", {
        params: { path: { provider: arg.provider } },
        body: arg.body,
      }),
    ),
  );
}

export function useSetOAuthClient() {
  return useAdminMutation(async (api, arg: { provider: string; body: Schemas["SetOAuthClient"] }) =>
    unwrap(
      await api.PUT("/api/instance/connections/{provider}/client", {
        params: { path: { provider: arg.provider } },
        body: arg.body,
      }),
    ),
  );
}

export function useRemoveOAuthClient() {
  return useAdminMutation(async (api, provider: string) =>
    unwrap(
      await api.DELETE("/api/instance/connections/{provider}/client", {
        params: { path: { provider } },
      }),
    ),
  );
}

// ---------------------------------------------------------------- mail the assistant prepared

export type PendingMail = Schemas["PendingMail"];

const outboxKey = (hid: string | null) => ["connections", hid, "outbox"] as const;

/**
 * Messages the assistant prepared, waiting for me to send them. Read again each time the panel
 * opens (a chat or an agent may have prepared one), after each assistant answer (every query
 * is), and every minute so expired ones drop out.
 */
export function usePendingMail(enabled = true) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: outboxKey(hid),
    queryFn: async () => unwrap(await api.GET("/api/mail/outbox")),
    enabled,
    refetchOnMount: "always",
    refetchInterval: 60_000,
  });
}

export function useSendPendingMail() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/api/mail/outbox/{id}/send", { params: { path: { id } } })),
    onSettled: () => qc.invalidateQueries({ queryKey: outboxKey(hid) }),
  });
}

export function useCancelPendingMail() {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.POST("/api/mail/outbox/{id}/cancel", { params: { path: { id } } })),
    onSettled: () => qc.invalidateQueries({ queryKey: outboxKey(hid) }),
  });
}
