import type { PhoneBackupAdapter, PhoneBackupStatus, PhoneFolder } from "@homy/core";
import { invoke } from "@tauri-apps/api/core";

declare global {
  interface Window {
    /** A phone stand-in for tests of the web build (see e2e/tests/phone.ts). */
    __HOMY_FAKE_PHONE__?: PhoneBackupAdapter;
  }
}

const call = <T>(command: string, args?: Record<string, unknown>) =>
  invoke<T>(`plugin:homy-photos|${command}`, args);

/** Phone backup through the native `homy-photos` plugin (iOS and Android). */
const tauriPhone: PhoneBackupAdapter = {
  info: () => call("info"),
  status: () => call<PhoneBackupStatus>("status"),
  requestPermission: async () =>
    (await call<{ permission: PhoneBackupStatus["permission"] }>("permission")).permission,
  folders: async () => (await call<{ folders: PhoneFolder[] }>("folders")).folders,
  configure: (config) => call("configure", config ? { ...config } : {}),
  sync: async (force) => (await call<{ started: boolean }>("sync", { force })).started,
  free: async (localIds) => (await call<{ deleted: string[] }>("free", { localIds })).deleted,
};

/** The phone adapter of this platform: the native plugin on phones, nothing on desktop. */
export async function detectPhone(): Promise<PhoneBackupAdapter | null> {
  if (window.__HOMY_FAKE_PHONE__) return window.__HOMY_FAKE_PHONE__;
  if (!("__TAURI_INTERNALS__" in window)) return null;
  try {
    // Only iOS and Android have the native side; desktop answers with an error.
    await tauriPhone.info();
    return tauriPhone;
  } catch {
    return null;
  }
}
