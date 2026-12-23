import { unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { createContext, createElement, type ReactNode, useContext, useEffect } from "react";
import { useMe } from "../hooks/households";
import { useApi, useSession } from "../provider";
import { calendarKeys } from "./calendar";
import { useAppEnabled } from "./index";

export interface CalendarDeviceStatus {
  connected: boolean;
  /** The account on the phone (the member's email). */
  account?: string | null;
  permission?: "granted" | "prompt";
  lastSync?: string | null;
  lastError?: string | null;
  /** The phone's name, for its app password. */
  device?: string;
  /** Android: the account syncs the phone's calendars. */
  calendars?: boolean;
  /** Android: the account syncs the phone's contacts. */
  contacts?: boolean;
}

/** What the Homy account on the device keeps in step. */
export interface DeviceSyncConfig {
  serverUrl: string;
  username: string;
  password: string;
  calendars: boolean;
  contacts: boolean;
}

/**
 * Adding Homy calendars and contacts to this device's own apps, implemented by the platform:
 * - `android`: the `homy-calendar` plugin adds a system account that syncs both ways;
 * - `apple`: iPhone, iPad and Mac install a configuration profile the device opens (it carries
 *   calendars and contacts, each when its app is on).
 */
export interface CalendarDeviceAdapter {
  kind: "android" | "apple";
  /** A name for the app password, e.g. "Pixel 8" or "iPhone". */
  name(): Promise<string>;
  /** Android: whether the account is on the phone. Apple can't tell: always not connected. */
  status(): Promise<CalendarDeviceStatus>;
  /** Android: add the account, or change what it syncs (asks for calendar or contacts access). */
  connect(config: DeviceSyncConfig): Promise<void>;
  /** Android: remove the account and its calendars from the phone. */
  disconnect(): Promise<void>;
  /** Android: sync now. */
  sync(): Promise<boolean>;
  /** Apple: open the profile in the system (Safari or System Settings). */
  open(url: string): Promise<void>;
}

const CalendarDeviceContext = createContext<CalendarDeviceAdapter | null>(null);

export function CalendarDeviceProvider({
  adapter,
  children,
}: {
  adapter: CalendarDeviceAdapter | null;
  children: ReactNode;
}) {
  return createElement(CalendarDeviceContext.Provider, { value: adapter }, children);
}

/** This device's way of adding calendars; null where only the manual details apply. */
export function useCalendarDevice(): CalendarDeviceAdapter | null {
  return useContext(CalendarDeviceContext);
}

export const deviceKey = ["calendar-device", "status"] as const;

export function useCalendarDeviceStatus() {
  const device = useCalendarDevice();
  return useQuery({
    queryKey: deviceKey,
    enabled: !!device,
    queryFn: () => (device as CalendarDeviceAdapter).status(),
  });
}

/** Add Homy calendars to this device: an app password for it, then the account or profile. */
export function useConnectCalendarDevice() {
  const device = useCalendarDevice();
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const serverUrl = useSession((s) => s.serverUrl) ?? "";
  const email = useMe().data?.user.email ?? "";
  return useMutation({
    mutationFn: async () => {
      if (!device) throw new Error("no calendar device");
      const name = await device.name();
      const server = serverUrl.replace(/\/$/, "");
      if (device.kind === "apple") {
        const link = unwrap(
          await api.POST("/api/calendar/devices/profile", {
            body: { name, server_url: server },
          }),
        );
        await device.open(server + link.path);
        return;
      }
      const status = await device.status().catch(() => null);
      const created = unwrap(await api.POST("/api/calendar/app-passwords", { body: { name } }));
      await device.connect({
        serverUrl: server,
        username: email,
        password: created.secret,
        calendars: true,
        // Contacts already on the phone stay.
        contacts: !!(status?.connected && status.contacts),
      });
    },
    onSettled: () => {
      void qc.invalidateQueries({ queryKey: deviceKey });
      void qc.invalidateQueries({ queryKey: calendarKeys.all(hid) });
    },
  });
}

/** Stop syncing calendars on this device; contacts, if any, keep syncing. */
export function useDisconnectCalendarDevice() {
  const device = useCalendarDevice();
  const api = useApi();
  const qc = useQueryClient();
  const serverUrl = useSession((s) => s.serverUrl) ?? "";
  const email = useMe().data?.user.email ?? "";
  return useMutation({
    mutationFn: async () => {
      if (!device) return;
      const status = await device.status().catch(() => null);
      if (!status?.connected || !status.contacts) return device.disconnect();
      const name = await device.name();
      const created = unwrap(await api.POST("/api/calendar/app-passwords", { body: { name } }));
      await device.connect({
        serverUrl: serverUrl.replace(/\/$/, ""),
        username: email,
        password: created.secret,
        calendars: false,
        contacts: true,
      });
    },
    onSettled: () => qc.invalidateQueries({ queryKey: deviceKey }),
  });
}

/** Whether to offer adding calendars here: the device can, Calendar is on, it isn't done. */
export function useCalendarDeviceOffer(): boolean {
  const device = useCalendarDevice();
  const status = useCalendarDeviceStatus();
  const on = useAppEnabled("calendar");
  if (!device || !on) return false;
  if (device.kind === "apple") return true;
  // An account from before contacts sync has no flags: it syncs calendars.
  return status.data?.connected === false || status.data?.calendars === false;
}

/** Signing out of Homy removes the account from the phone. */
export function useCalendarDeviceSession() {
  const device = useCalendarDevice();
  const hydrated = useSession((s) => s.hydrated);
  const token = useSession((s) => s.token);
  const qc = useQueryClient();
  useEffect(() => {
    if (device?.kind !== "android" || !hydrated || token) return;
    void (async () => {
      const status = await device.status().catch(() => null);
      if (status?.connected) {
        await device.disconnect();
        void qc.invalidateQueries({ queryKey: deviceKey });
      }
    })();
  }, [device, hydrated, token, qc]);
}
