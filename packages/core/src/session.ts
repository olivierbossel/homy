import { createStore } from "zustand/vanilla";
import type { KeyValueStorage } from "./storage";

const KEY = "homy.session";

export interface SessionState {
  /** Base URL of the self-hosted server, e.g. https://homy.example.ch */
  serverUrl: string | null;
  token: string | null;
  householdId: string | null;
  hydrated: boolean;
}

export interface SessionActions {
  hydrate(): Promise<void>;
  setServerUrl(url: string): void;
  signIn(token: string): void;
  setHousehold(id: string | null): void;
  signOut(): void;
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
      const { serverUrl, token, householdId } = get();
      void storage.setItem(KEY, JSON.stringify({ serverUrl, token, householdId }));
    };
    return {
      serverUrl: defaults.serverUrl ?? null,
      token: null,
      householdId: null,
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
      },
    };
  });
  return store;
}
