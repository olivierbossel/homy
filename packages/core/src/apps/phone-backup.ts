import { unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { createContext, createElement, type ReactNode, useContext, useEffect } from "react";
import { useApi, useHomy, useSession } from "../provider";
import type { Space } from "../spaces";
import {
  type Device,
  type DeviceFolder,
  type DeviceSettings,
  deviceKeys,
  foldersScope,
} from "./devices";

/** A folder of the phone's library: an album or smart album on iOS, a bucket on Android. */
export interface PhoneFolder {
  id: string;
  name: string;
  count: number;
  /** `library` is the whole camera roll (Recents on iOS, Camera on Android). */
  kind: "library" | "smart" | "album";
}

export type PhonePermission = "granted" | "limited" | "denied" | "prompt";

export interface PhoneBackupRun {
  running: boolean;
  phase: "idle" | "scanning" | "uploading" | "done";
  total: number;
  done: number;
  failed: number;
  lastRun?: string | null;
  lastError?: string | null;
}

export interface PhoneBackupStatus {
  permission: PhonePermission;
  /** Backup is on: the phone knows where to send and backs up by itself. */
  configured: boolean;
  deviceId?: string | null;
  backup: PhoneBackupRun;
}

export interface PhoneBackupConfig {
  serverUrl: string;
  token: string;
  deviceId: string;
  wifiOnly: boolean;
  chargingOnly: boolean;
}

/**
 * The phone's side of Phone backup, implemented natively (the `homy-photos` Tauri plugin) and
 * faked in tests. The native side backs up on its own, also in the background.
 */
export interface PhoneBackupAdapter {
  info(): Promise<{ name: string; model: string; platform: "ios" | "android"; appVersion: string }>;
  status(): Promise<PhoneBackupStatus>;
  requestPermission(): Promise<PhonePermission>;
  folders(): Promise<PhoneFolder[]>;
  /** Start backing up to this server as this device, or stop (`null`). */
  configure(config: PhoneBackupConfig | null): Promise<void>;
  /** Back up now; `force` ignores Wi-Fi only. False when a run is already going. */
  sync(force: boolean): Promise<boolean>;
  /** Delete these assets from the phone (the system asks first); returns those deleted. */
  free(localIds: string[]): Promise<string[]>;
}

const PhoneBackupContext = createContext<PhoneBackupAdapter | null>(null);

/** Give the app's phone adapter (none on desktop and the web). */
export function PhoneBackupProvider({
  adapter,
  children,
}: {
  adapter: PhoneBackupAdapter | null;
  children: ReactNode;
}) {
  return createElement(PhoneBackupContext.Provider, { value: adapter }, children);
}

/** The phone adapter: `null` on desktop and the web. */
export function usePhoneAdapter(): PhoneBackupAdapter | null {
  return useContext(PhoneBackupContext);
}

const phoneKeys = {
  status: ["phone", "status"] as const,
  folders: ["phone", "folders"] as const,
};

/** How backup stands on this phone; polled every second while a run goes. */
export function usePhoneStatus() {
  const phone = usePhoneAdapter();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const q = useQuery({
    queryKey: phoneKeys.status,
    enabled: !!phone,
    queryFn: () => (phone as PhoneBackupAdapter).status(),
    refetchInterval: (q) => (q.state.data?.backup.running ? 1000 : 15_000),
  });
  // A run just ended: what Homy holds for this phone changed.
  const lastRun = q.data?.backup.lastRun;
  useEffect(() => {
    if (lastRun) void qc.invalidateQueries({ queryKey: deviceKeys.all(hid) });
  }, [lastRun, qc, hid]);
  return q;
}

export function usePhoneFolders(enabled: boolean) {
  const phone = usePhoneAdapter();
  return useQuery({
    queryKey: phoneKeys.folders,
    enabled: !!phone && enabled,
    queryFn: () => (phone as PhoneBackupAdapter).folders(),
  });
}

export function useRequestPhonePermission() {
  const phone = usePhoneAdapter();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: () => (phone as PhoneBackupAdapter).requestPermission(),
    onSettled: () => qc.invalidateQueries({ queryKey: ["phone"] }),
  });
}

/**
 * The phone's folders with their rules: folders kept from `rules`, new ones added off (the whole
 * library on, to the timeline, when nothing is set yet). The library comes first.
 */
export function mergeFolders(
  phone: PhoneFolder[],
  rules: DeviceFolder[],
  space: Space = "mine",
): DeviceFolder[] {
  const byId = new Map(rules.map((r) => [r.folder_id, r]));
  const fresh = rules.length === 0;
  const rank = (f: PhoneFolder) => (f.kind === "library" ? 0 : f.kind === "album" ? 1 : 2);
  return [...phone]
    .sort((a, b) => rank(a) - rank(b) || b.count - a.count || a.name.localeCompare(b.name))
    .map((f) => {
      const rule = byId.get(f.id);
      return {
        folder_id: f.id,
        name: f.name,
        item_count: f.count,
        enabled: rule ? rule.enabled : fresh && f.kind === "library",
        album_id: rule?.album_id ?? null,
        space: rule?.space ?? space,
        pattern: rule?.pattern ?? null,
      };
    });
}

function configOf(
  serverUrl: string | null,
  token: string,
  device: Pick<Device, "id" | "settings">,
): PhoneBackupConfig {
  return {
    serverUrl: serverUrl || globalThis.location?.origin || "",
    token,
    deviceId: device.id,
    wifiOnly: device.settings.wifi_only ?? true,
    chargingOnly: device.settings.charging_only ?? false,
  };
}

/** Turn backup on: register this phone (or reuse it), set its folders and start. */
export function useStartPhoneBackup() {
  const phone = usePhoneAdapter();
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const serverUrl = useSession((s) => s.serverUrl);
  const token = useSession((s) => s.token);
  return useMutation({
    mutationFn: async ({ space }: { space: Space }) => {
      if (!phone || !token) throw new Error("no phone");
      const status = await phone.status();
      let device: Device | null = null;
      if (status.deviceId) {
        const r = await api.GET("/api/devices/{id}", {
          params: { path: { id: status.deviceId } },
        });
        device = r.data ?? null;
      }
      if (!device) {
        const info = await phone.info();
        device = unwrap(
          await api.POST("/api/devices", {
            body: { name: info.name, platform: info.platform, app_version: info.appVersion },
          }),
        );
        const rules = mergeFolders(await phone.folders(), [], space);
        unwrap(
          await api.PUT("/api/devices/{id}/folders", {
            params: { path: { id: device.id } },
            body: rules,
          }),
        );
      }
      await phone.configure(configOf(serverUrl, token, device));
      await phone.sync(false);
      return device;
    },
    onSettled: () => {
      qc.invalidateQueries({ queryKey: ["phone"] });
      qc.invalidateQueries({ queryKey: deviceKeys.all(hid) });
    },
  });
}

/** Turn backup off on this phone. The device and its photos stay. */
export function useStopPhoneBackup() {
  const phone = usePhoneAdapter();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async () => phone?.configure(null),
    onSettled: () => qc.invalidateQueries({ queryKey: ["phone"] }),
  });
}

export function usePhoneSync() {
  const phone = usePhoneAdapter();
  const qc = useQueryClient();
  return useMutation({
    // After the album rules still being saved: the backup files photos by them.
    scope: foldersScope,
    mutationFn: async () => phone?.sync(true),
    onSettled: () => qc.invalidateQueries({ queryKey: phoneKeys.status }),
  });
}

/** Change how this phone backs up, on Homy and in the phone's scheduling. */
export function useSavePhoneSettings() {
  const phone = usePhoneAdapter();
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const serverUrl = useSession((s) => s.serverUrl);
  const token = useSession((s) => s.token);
  return useMutation({
    mutationFn: async ({ id, settings }: { id: string; settings: DeviceSettings }) => {
      const device = unwrap(
        await api.PATCH("/api/devices/{id}", { params: { path: { id } }, body: { settings } }),
      );
      if (phone && token) await phone.configure(configOf(serverUrl, token, device));
      return device;
    },
    onSettled: () => qc.invalidateQueries({ queryKey: deviceKeys.all(hid) }),
  });
}

/** What this phone can free: backed-up assets, those taken before `before` when set. */
export function useFreeable(deviceId: string | null, before: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  return useQuery({
    queryKey: [...deviceKeys.all(hid), deviceId, "freeable", before],
    enabled: !!deviceId,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/devices/{id}/backed-up", {
          params: {
            path: { id: deviceId ?? "" },
            query: { before: before ?? undefined, limit: 5000 },
          },
        }),
      ),
  });
}

/** Free up space: delete backed-up photos from the phone (it asks first), then forget them. */
export function useFreeUpSpace() {
  const phone = usePhoneAdapter();
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: async ({ deviceId, localIds }: { deviceId: string; localIds: string[] }) => {
      if (!phone) return [];
      const deleted = await phone.free(localIds);
      if (deleted.length) {
        unwrap(
          await api.POST("/api/devices/{id}/assets/forget", {
            params: { path: { id: deviceId } },
            body: { local_ids: deleted },
          }),
        );
      }
      return deleted;
    },
    onSettled: () => qc.invalidateQueries({ queryKey: deviceKeys.all(hid) }),
  });
}

/**
 * Keep the phone in step with the session: signing out stops backup on this phone; signing in
 * again (a new token) hands the phone the new one.
 */
export function usePhoneBackupSession() {
  const phone = usePhoneAdapter();
  const { api } = useHomy();
  const hydrated = useSession((s) => s.hydrated);
  const token = useSession((s) => s.token);
  const serverUrl = useSession((s) => s.serverUrl);
  useEffect(() => {
    // Before the saved session loads, "no token" means nothing yet.
    if (!phone || !hydrated) return;
    let gone = false;
    void (async () => {
      const status = await phone.status().catch(() => null);
      if (gone || !status?.configured) return;
      if (!token) {
        await phone.configure(null);
        return;
      }
      if (!status.deviceId) return;
      const r = await api.GET("/api/devices/{id}", {
        params: { path: { id: status.deviceId } },
      });
      if (gone) return;
      if (r.data) await phone.configure(configOf(serverUrl, token, r.data));
      // Another member signed in on this phone: their backup starts from their own settings.
      else if (r.response.status === 404) await phone.configure(null);
    })();
    return () => {
      gone = true;
    };
  }, [phone, api, hydrated, token, serverUrl]);
}
