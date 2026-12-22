import type { KeyValueStorage } from "@homy/core";

/** Web + Tauri webview storage (localStorage persists in the Tauri app data dir). */
export const webStorage: KeyValueStorage = {
  getItem: (k) => window.localStorage.getItem(k),
  setItem: (k, v) => window.localStorage.setItem(k, v),
  removeItem: (k) => window.localStorage.removeItem(k),
};
