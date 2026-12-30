import { type ApiClient, createApiClient } from "@homy/api-client";
import {
  MutationCache,
  QueryCache,
  type QueryClient,
  QueryClientProvider,
} from "@tanstack/react-query";
import { createContext, type ReactNode, useContext, useEffect, useMemo, useState } from "react";
import { useStore } from "zustand";
import { connectRemote, type RemoteAdapter } from "./hooks/remote";
import type { Problems } from "./problems";
import { HomyQueryClient } from "./query-client";
import { baseUrl, createSessionStore, type SessionStore } from "./session";
import type { SetupAdapter } from "./setup";
import type { KeyValueStorage } from "./storage";

interface HomyContextValue {
  api: ApiClient;
  session: SessionStore;
  queryClient: QueryClient;
  /** What this device keeps for the member. */
  storage: KeyValueStorage;
  /** What breaks in the app, for the server's logs and for reports. */
  problems: Problems;
  /** Opens the server's tunnel (desktop and mobile apps); absent in a browser. */
  remote?: RemoteAdapter;
  /** Finds servers, scans codes (installed apps); absent in a browser. */
  setup?: SetupAdapter;
}

const HomyContext = createContext<HomyContextValue | null>(null);

export interface HomyProviderProps {
  storage: KeyValueStorage;
  problems: Problems;
  /** Server URL used until the user picks one (e.g. the dev server). */
  defaultServerUrl?: string;
  fetch?: typeof globalThis.fetch;
  /** Opens the server's tunnel, so the app reaches it away from home. */
  remote?: RemoteAdapter;
  /** How an installed app finds and checks a server. */
  setup?: SetupAdapter;
  children: ReactNode;
}

export function HomyProvider({
  storage,
  problems,
  defaultServerUrl,
  fetch,
  remote,
  setup,
  children,
}: HomyProviderProps) {
  const [session] = useState(() =>
    createSessionStore(storage, { serverUrl: defaultServerUrl ?? null }),
  );
  const [queryClient] = useState(
    () =>
      new HomyQueryClient({
        queryCache: new QueryCache({ onError: (e) => problems.failed(e) }),
        mutationCache: new MutationCache({ onError: (e) => problems.failed(e) }),
        defaultOptions: {
          queries: {
            staleTime: 30_000,
            retry: (count, err) => count < 2 && !(err as { status?: number })?.status,
          },
        },
      }),
  );
  const serverUrl = useStore(session, baseUrl);

  useEffect(() => {
    void session
      .getState()
      .hydrate()
      .then(() => connectRemote(session, remote));
  }, [session, remote]);

  const api = useMemo(
    () =>
      createApiClient({
        baseUrl: serverUrl ?? "",
        fetch,
        getToken: () => session.getState().token,
        getHouseholdId: () => session.getState().householdId,
        onAnswer: (a) => {
          if (a.route !== "/api/logs/app") problems.heard(a);
        },
        onUnauthorized: () => {
          if (session.getState().token) {
            session.getState().signOut();
            queryClient.clear();
          }
        },
      }),
    [serverUrl, fetch, session, queryClient, problems],
  );

  useEffect(
    () =>
      problems.connect(
        session,
        async (body) => (await api.POST("/api/logs/app", { body })).response.status,
      ),
    [api, session, problems],
  );

  const value = useMemo(
    () => ({ api, session, queryClient, storage, problems, remote, setup }),
    [api, session, queryClient, storage, problems, remote, setup],
  );
  return (
    <HomyContext.Provider value={value}>
      <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
    </HomyContext.Provider>
  );
}

export function useHomy(): HomyContextValue {
  const ctx = useContext(HomyContext);
  if (!ctx) throw new Error("useHomy must be used inside <HomyProvider>");
  return ctx;
}

export function useApi(): ApiClient {
  return useHomy().api;
}

/** Select from the session store. */
export function useSession<T>(selector: (s: ReturnType<SessionStore["getState"]>) => T): T {
  return useStore(useHomy().session, selector);
}
