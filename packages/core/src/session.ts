import { createStore } from "zustand/vanilla";
import type { KeyValueStorage } from "./storage";

const KEY = "homy.session";
/** What the member opened lately (palette-search.ts): forgotten when they sign out. */
export const RECENTS_KEY = "homy.palette.recents";

export interface SessionState {
  /** Base URL of the self-hosted server, e.g. https://homy.example.ch */
  serverUrl: string | null;
  token: string | null;
  householdId: string | null;
  /** Pairing code of the server's tunnel, to reach it from anywhere (desktop and mobile apps). */
  remoteTicket: string | null;
  /** Loopback address of the open tunnel, used instead of `serverUrl` while set. Not saved. */
  tunnelUrl: string | null;
  hydrated: boolean;
}

export interface SessionActions {
  hydrate(): Promise<void>;
  setServerUrl(url: string): void;
  /** Goes to a server chosen in the setup, forgetting how the previous one was reached. */
  setServer(to: Pick<SessionState, "serverUrl" | "remoteTicket" | "tunnelUrl">): void;
  signIn(token: string): void;
  setHousehold(id: string | null): void;
  setRemoteTicket(ticket: string | null): void;
  setTunnelUrl(url: string | null): void;
  signOut(): void;
}

/** The address requests go to: the tunnel while it is open, else the server's. */
export function baseUrl(s: Pick<SessionState, "serverUrl" | "tunnelUrl">): string | null {
  return s.tunnelUrl ?? s.serverUrl;
}

export type SessionStore = ReturnType<typeof createSessionStore>;

export function normalizeServerUrl(input: string): string {
  let url = input.trim();
  if (!/^https?:\/\//i.test(url)) url = `https://${url}`;
  return url.replace(/\/+$/, "");
}

export function createSessionStore(storage: KeyValueStorage, defaults: Partial<SessionState> = {}) {
  const store = createStore<SessionState & SessionActions>()((set, get) => {
    const persist = () => {
      const { serverUrl, token, householdId, remoteTicket } = get();
      void storage.setItem(KEY, JSON.stringify({ serverUrl, token, householdId, remoteTicket }));
    };
    return {
      serverUrl: defaults.serverUrl ?? null,
      token: null,
      householdId: null,
      remoteTicket: null,
      tunnelUrl: null,
      hydrated: false,
      async hydrate() {
        try {
          const raw = await storage.getItem(KEY);
          if (raw) {
            const saved = JSON.parse(raw) as Partial<SessionState>;
            set({
              serverUrl: saved.serverUrl ?? get().serverUrl,
              token: saved.token ?? null,
              householdId: saved.householdId ?? null,
              remoteTicket: saved.remoteTicket ?? null,
            });
          }
        } finally {
          set({ hydrated: true });
        }
      },
      setServerUrl(url) {
        set({ serverUrl: normalizeServerUrl(url) });
        persist();
      },
      setServer(to) {
        set(to);
        persist();
      },
      setRemoteTicket(remoteTicket) {
        set({ remoteTicket });
        persist();
      },
      setTunnelUrl(tunnelUrl) {
        set({ tunnelUrl });
      },
      signIn(token) {
        set({ token });
        persist();
      },
      setHousehold(householdId) {
        set({ householdId });
        persist();
      },
      signOut() {
        set({ token: null, householdId: null });
        persist();
        void storage.removeItem(RECENTS_KEY);
      },
    };
  });
  return store;
}
