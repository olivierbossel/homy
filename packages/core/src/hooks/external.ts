import { type ApiClient, createApiClient, type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";
import { useApi, useSession } from "../provider";
import { baseUrl } from "../session";

export type ExternalApp = Schemas["ExternalApp"];
export type OpenedApp = Schemas["OpenedExternal"];

const externalKeys = {
  all: (hid: string | null) => ["external", hid] as const,
  members: (hid: string | null, app: string) => ["external", hid, "members", app] as const,
  usage: (hid: string | null, app: string) => ["external", hid, "usage", app] as const,
};

/** The packages that come with Homy: every one for the owner, for others those they have. */
export function useExternalApps() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: externalKeys.all(hid),
    enabled: !!hid,
    queryFn: async () => unwrap(await api.GET("/api/external-apps")),
  });
}

/** Who has the app, for its owner. */
export function useExternalMembers(app: string, enabled: boolean) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: externalKeys.members(hid, app),
    enabled,
    queryFn: async () =>
      unwrap(await api.GET("/api/external-apps/{app}/members", { params: { path: { app } } })),
  });
}

/** How many records removing the app deletes. */
export function useExternalUsage(app: string, enabled: boolean) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: externalKeys.usage(hid, app),
    enabled,
    staleTime: 0,
    queryFn: async () =>
      unwrap(await api.GET("/api/external-apps/{app}/usage", { params: { path: { app } } })),
  });
}

function useExternalMutation<T>(fn: (api: ApiClient, arg: T) => Promise<unknown>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    // Not waited for: what the caller does next (close its window) comes before the new list.
    onSettled: () => void qc.invalidateQueries({ queryKey: externalKeys.all(hid) }),
  });
}

/** Install an app, or grant what its new version also asks for. */
export const useInstallExternal = () =>
  useExternalMutation(async (api, { app, permissions }: { app: string; permissions: string[] }) =>
    unwrap(
      await api.PUT("/api/external-apps/{app}", {
        params: { path: { app } },
        body: { permissions },
      }),
    ),
  );

export const useSetExternal = () =>
  useExternalMutation(async (api, { app, enabled }: { app: string; enabled: boolean }) =>
    unwrap(
      await api.PATCH("/api/external-apps/{app}", { params: { path: { app } }, body: { enabled } }),
    ),
  );

export const useRemoveExternal = () =>
  useExternalMutation(async (api, app: string) =>
    unwrap(await api.DELETE("/api/external-apps/{app}", { params: { path: { app } } })),
  );

export const useSetExternalMember = () =>
  useExternalMutation(
    async (api, { app, userId, enabled }: { app: string; userId: string; enabled: boolean }) =>
      unwrap(
        await api.PUT("/api/external-apps/{app}/members/{user_id}", {
          params: { path: { app, user_id: userId } },
          body: { enabled },
        }),
      ),
  );

/** What the app may do with a member's own data. */
export const useAllowExternal = () =>
  useExternalMutation(
    async (
      api,
      { app, userId, permissions }: { app: string; userId: string; permissions: string[] },
    ) =>
      unwrap(
        await api.PUT("/api/external-apps/{app}/allowed/{user_id}", {
          params: { path: { app, user_id: userId } },
          body: { permissions },
        }),
      ),
  );

/** A call of the frame, as the SDK sends it. Nothing in it is trusted. */
export interface ExternalCall {
  call: string;
  args: Record<string, unknown>;
}

/** Renewed this long before it ends, in ms. */
const EARLY = 60_000;

/**
 * What an open app reaches Homy with: a client that holds the app's own token, never the member's,
 * so that the server decides what the app may do.
 */
export function createExternalCaller(
  api: ApiClient,
  server: string,
  app: string,
  first: OpenedApp,
) {
  let opened = first;
  const own = createApiClient({ baseUrl: server, getToken: () => opened.token });

  // What each call of the SDK does. The server checks what is sent, so nothing is checked here.
  const V1 = "/api/ext/v1";
  const area = (path: string, lists: boolean) => ({
    ...(lists && { lists: () => send("GET", `${path.split("/")[0]}/lists`) }),
    list: (a: ExternalCall["args"]) => send("GET", path, { query: a.query }),
    add: (a: ExternalCall["args"]) => send("POST", path, { body: a.data }),
    update: (a: ExternalCall["args"]) => send("PATCH", `${path}/{id}`, { id: a.id, body: a.data }),
    remove: (a: ExternalCall["args"]) => send("DELETE", `${path}/{id}`, { id: a.id }),
  });
  const send = async (
    method: "GET" | "POST" | "PATCH" | "DELETE",
    path: string,
    { id, query, body }: { id?: unknown; query?: unknown; body?: unknown } = {},
  ) => {
    // The paths are the four below: only what goes in them comes from the app.
    const request = own[method] as unknown as (path: string, init: object) => never;
    const params = { query, path: { id: String(id) } };
    return unwrap(await request(`${V1}/${path}`, { params, body })) ?? null;
  };
  const areas = new Map<string, Record<string, (a: ExternalCall["args"]) => Promise<unknown>>>(
    Object.entries({
      calendar: area("calendar/events", false),
      todo: area("todo/tasks", true),
      contacts: area("contacts", false),
      shopping: area("shopping/items", true),
    }) as never,
  );

  return async ({ call, args }: ExternalCall): Promise<unknown> => {
    if (Date.parse(opened.expires_at) - Date.now() < EARLY)
      opened = unwrap(
        await api.POST("/api/external-apps/{app}/open", { params: { path: { app } } }),
      );
    const collection = String(args.collection ?? "");
    const id = String(args.id ?? "");
    const data = args.data as Record<string, never>;
    const space = args.space as string | undefined;
    switch (call) {
      case "marks":
        return unwrap(await own.GET("/api/ext/v1/marks"));
      case "me":
        return unwrap(await own.GET("/api/ext/v1/me"));
      case "records.list":
        return unwrap(
          await own.GET("/api/ext/v1/records/{collection}", {
            params: { path: { collection }, query: args.query as Record<string, never> },
          }),
        );
      case "records.get":
        return unwrap(
          await own.GET("/api/ext/v1/records/{collection}/{id}", {
            params: { path: { collection, id } },
          }),
        );
      case "records.add":
        return unwrap(
          await own.POST("/api/ext/v1/records/{collection}", {
            params: { path: { collection } },
            body: { data, space },
          }),
        );
      case "records.update":
        return unwrap(
          await own.PUT("/api/ext/v1/records/{collection}/{id}", {
            params: { path: { collection, id } },
            body: { data, space, version: Number(args.version) },
          }),
        );
      case "records.remove":
        unwrap(
          await own.DELETE("/api/ext/v1/records/{collection}/{id}", {
            params: { path: { collection, id } },
          }),
        );
        return null;
      default: {
        const [name = "", verb = ""] = call.split(".");
        const known = areas.get(name);
        if (known && Object.hasOwn(known, verb)) return known[verb]?.(args);
        throw new Error(`unknown call: ${call.slice(0, 40)}`);
      }
    }
  };
}

/** Opens an app, or its card for Today: where its frame is, and how it calls. */
export function useOpenExternal({ id: app, page, today }: ExternalApp["manifest"], card: boolean) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const server = useSession(baseUrl) ?? "";
  const opened = useQuery({
    queryKey: ["external-open", hid, app, card],
    // One frame for each visit: an address is never used twice.
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: 0,
    refetchOnWindowFocus: false,
    queryFn: async () =>
      unwrap(await api.POST("/api/external-apps/{app}/open", { params: { path: { app } } })),
  });
  const { data } = opened;
  const call = useMemo(
    () => data && createExternalCaller(api, server, app, data),
    [api, server, app, data],
  );
  return {
    error: opened.error,
    server,
    frame:
      data && `${server}${card && today ? data.frame.slice(0, -page.length) + today : data.frame}`,
    call,
  };
}
