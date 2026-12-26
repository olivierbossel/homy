import type { KeyValueStorage } from "@homy/core";
import { simulatedStorage } from "@/dev/simulation";

/**
 * What this device remembers: localStorage (the Tauri app keeps it in its data dir). In
 * development, a tab opened as another member has its own (src/dev/simulation.ts).
 */
export const deviceStorage: Pick<Storage, "getItem" | "setItem" | "removeItem"> =
  (import.meta.env.DEV && simulatedStorage) || globalThis.localStorage;

export const webStorage: KeyValueStorage = {
  getItem: (k) => deviceStorage.getItem(k),
  setItem: (k, v) => deviceStorage.setItem(k, v),
  removeItem: (k) => deviceStorage.removeItem(k),
};
