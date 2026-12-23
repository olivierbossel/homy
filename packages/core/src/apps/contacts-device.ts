import { unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMe } from "../hooks/households";
import { useApi, useSession } from "../provider";
import { deviceKey, useCalendarDevice, useCalendarDeviceStatus } from "./calendar-device";
import { contactKeys } from "./contacts";
import { useAppEnabled } from "./index";

/**
 * Homy contacts on this device, through the same account as calendars: on Android the "Homy"
 * account also syncs the phone's contacts; Apple devices get a profile with a CardDAV account.
 */

function usePasswordsKey() {
  const hid = useSession((s) => s.householdId);
  return [...contactKeys.all(hid), "app-passwords"];
}

/** Whether to offer adding contacts here: the device can, Contacts is on, it isn't done. */
export function useContactsDeviceOffer(): boolean {
  const device = useCalendarDevice();
  const status = useCalendarDeviceStatus();
  const on = useAppEnabled("contacts");
  if (!device || !on) return false;
  if (device.kind === "apple") return true;
  return status.data != null && !(status.data.connected && status.data.contacts);
}

/** Whether this device syncs the member's contacts (Android only; Apple can't tell). */
export function useContactsOnDevice(): boolean {
  const status = useCalendarDeviceStatus();
  return !!(status.data?.connected && status.data.contacts);
}

/** Add Homy contacts to this device: an app password for it, then the account or profile. */
export function useConnectContactsDevice() {
  const device = useCalendarDevice();
  const api = useApi();
  const qc = useQueryClient();
  const serverUrl = useSession((s) => s.serverUrl) ?? "";
  const email = useMe().data?.user.email ?? "";
  const calendarOn = useAppEnabled("calendar");
  const passwords = usePasswordsKey();
  return useMutation({
    mutationFn: async () => {
      if (!device) throw new Error("no device");
      const name = await device.name();
      const server = serverUrl.replace(/\/$/, "");
      if (device.kind === "apple") {
        const link = unwrap(
          await api.POST("/api/contacts/devices/profile", { body: { name, server_url: server } }),
        );
        await device.open(server + link.path);
        return;
      }
      const status = await device.status().catch(() => null);
      const created = unwrap(await api.POST("/api/contacts/app-passwords", { body: { name } }));
      await device.connect({
        serverUrl: server,
        username: email,
        password: created.secret,
        // Calendars already on the phone stay (an older account has no flag: it syncs them).
        calendars: calendarOn && !!status?.connected && status.calendars !== false,
        contacts: true,
      });
    },
    onSettled: () => {
      void qc.invalidateQueries({ queryKey: deviceKey });
      void qc.invalidateQueries({ queryKey: passwords });
    },
  });
}

/** Stop syncing contacts on this device; calendars, if any, keep syncing. */
export function useDisconnectContactsDevice() {
  const device = useCalendarDevice();
  const api = useApi();
  const qc = useQueryClient();
  const serverUrl = useSession((s) => s.serverUrl) ?? "";
  const email = useMe().data?.user.email ?? "";
  return useMutation({
    mutationFn: async () => {
      if (!device) return;
      const status = await device.status();
      if (!status.connected) return;
      if (!status.calendars) {
        await device.disconnect();
        return;
      }
      const name = await device.name();
      const created = unwrap(await api.POST("/api/contacts/app-passwords", { body: { name } }));
      await device.connect({
        serverUrl: serverUrl.replace(/\/$/, ""),
        username: email,
        password: created.secret,
        calendars: true,
        contacts: false,
      });
    },
    onSettled: () => qc.invalidateQueries({ queryKey: deviceKey }),
  });
}

/** My app passwords (the same ones Calendar lists): one per device or app that syncs. */
export function useContactsAppPasswords() {
  const api = useApi();
  const key = usePasswordsKey();
  return useQuery({
    queryKey: key,
    queryFn: async () => unwrap(await api.GET("/api/contacts/app-passwords")),
  });
}

export function useCreateContactsAppPassword() {
  const api = useApi();
  const qc = useQueryClient();
  const key = usePasswordsKey();
  return useMutation({
    mutationFn: async (name: string) =>
      unwrap(await api.POST("/api/contacts/app-passwords", { body: { name } })),
    onSettled: () => qc.invalidateQueries({ queryKey: key }),
  });
}

export function useRevokeContactsAppPassword() {
  const api = useApi();
  const qc = useQueryClient();
  const key = usePasswordsKey();
  return useMutation({
    mutationFn: async (id: string) =>
      unwrap(await api.DELETE("/api/contacts/app-passwords/{id}", { params: { path: { id } } })),
    onSettled: () => qc.invalidateQueries({ queryKey: key }),
  });
}
