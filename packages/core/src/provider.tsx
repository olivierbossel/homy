import { type ApiClient, createApiClient } from "@homy/api-client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { createContext, type ReactNode, useContext, useEffect, useMemo, useState } from "react";
import { useStore } from "zustand";
import { connectRemote, type RemoteAdapter } from "./hooks/remote";
import { baseUrl, createSessionStore, type SessionStore } from "./session";
import type { KeyValueStorage } from "./storage";

interface HomyContextValue {
  api: ApiClient;
  session: SessionStore;
  queryClient: QueryClient;
  /** Opens the server's tunnel (desktop and mobile apps); absent in a browser. */
  remote?: RemoteAdapter;
}

const HomyContext = createContext<HomyContextValue | null>(null);

export interface HomyProviderProps {
  storage: KeyValueStorage;
  /** Server URL used until the user picks one (e.g. the dev server). */
  defaultServerUrl?: string;
  fetch?: typeof globalThis.fetch;
  /** Opens the server's tunnel, so the app reaches it away from home. */
  remote?: RemoteAdapter;
  children: ReactNode;
}

export function HomyProvider({
  storage,
  defaultServerUrl,
  fetch,
  remote,
  children,
}: HomyProviderProps) {
  const [session] = useState(() =>
    createSessionStore(storage, { serverUrl: defaultServerUrl ?? null }),
  );
  const [queryClient] = useState(
    () =>
      new QueryClient({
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
        onUnauthorized: () => {
          if (session.getState().token) {
            session.getState().signOut();
            queryClient.clear();
          }
        },
      }),
    [serverUrl, fetch, session, queryClient],
  );

  const value = useMemo(
    () => ({ api, session, queryClient, remote }),
    [api, session, queryClient, remote],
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
