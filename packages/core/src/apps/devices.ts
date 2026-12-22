import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useIsGuest } from "../hooks/members";
import { useApi, useSession } from "../provider";
import { useAppEnabled } from "./index";

export type Device = Schemas["Device"];
export type DeviceFolder = Schemas["DeviceFolder"];
export type DeviceSettings = Schemas["DeviceSettings"];

export const deviceKeys = {
  all: (hid: string | null) => ["devices", hid] as const,
  folders: (hid: string | null, id: string) => ["devices", hid, id, "folders"] as const,
};

/** Phone backup is part of Photos, for members (guests have no devices). */
export function usePhoneBackupAvailable() {
  const on = useAppEnabled("photos");
  const guest = useIsGuest();
  return on && !guest;
}

/** The member's own devices that back up photos. */
export function useDevices() {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = usePhoneBackupAvailable();
  return useQuery({
    queryKey: deviceKeys.all(hid),
    enabled: on,
    queryFn: async () => unwrap(await api.GET("/api/devices")),
  });
}

function useDeviceMutation<T, R>(fn: (api: ReturnType<typeof useApi>, arg: T) => Promise<R>) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  return useMutation({
    mutationFn: (arg: T) => fn(api, arg),
    onSettled: () => qc.invalidateQueries({ queryKey: deviceKeys.all(hid) }),
  });
}

export function useRegisterDevice() {
  return useDeviceMutation(async (api, body: Schemas["NewDevice"]) =>
    unwrap(await api.POST("/api/devices", { body })),
  );
}

export function useUpdateDevice() {
  return useDeviceMutation(async (api, { id, ...body }: { id: string } & Schemas["UpdateDevice"]) =>
    unwrap(await api.PATCH("/api/devices/{id}", { params: { path: { id } }, body })),
  );
}

/** Forget a device; its photos stay in Homy. */
export function useDeleteDevice() {
  return useDeviceMutation(async (api, id: string) =>
    unwrap(await api.DELETE("/api/devices/{id}", { params: { path: { id } } })),
  );
}

export function useDeviceFolders(id: string | null) {
  const api = useApi();
  const hid = useSession((s) => s.householdId);
  const on = usePhoneBackupAvailable();
  return useQuery({
    queryKey: deviceKeys.folders(hid, id ?? ""),
    enabled: on && !!id,
    queryFn: async () =>
      unwrap(await api.GET("/api/devices/{id}/folders", { params: { path: { id: id ?? "" } } })),
  });
}

export function useSetDeviceFolders() {
  return useDeviceMutation(async (api, { id, folders }: { id: string; folders: DeviceFolder[] }) =>
    unwrap(await api.PUT("/api/devices/{id}/folders", { params: { path: { id } }, body: folders })),
  );
}

export type DeviceState = "never" | "waiting" | "failed" | "upToDate";

/** How a device's backup stands, from what it last reported. */
export function deviceState(d: Pick<Device, "last_sync" | "pending" | "failed">): DeviceState {
  if (d.failed > 0) return "failed";
  if (d.pending > 0) return "waiting";
  if (!d.last_sync) return "never";
  return "upToDate";
}
