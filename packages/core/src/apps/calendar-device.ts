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
}

/**
 * Adding Homy calendars to this device's own calendar, implemented by the platform:
 * - `android`: the `homy-calendar` plugin adds a system account that syncs both ways;
 * - `apple`: iPhone, iPad and Mac install a configuration profile the device opens.
 */
export interface CalendarDeviceAdapter {
  kind: "android" | "apple";
  /** A name for the app password, e.g. "Pixel 8" or "iPhone". */
  name(): Promise<string>;
  /** Android: whether the account is on the phone. Apple can't tell: always not connected. */
  status(): Promise<CalendarDeviceStatus>;
  /** Android: add the account (asks for calendar access first). */
  connect(config: { serverUrl: string; username: string; password: string }): Promise<void>;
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

const deviceKey = ["calendar-device", "status"] as const;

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
      const created = unwrap(await api.POST("/api/calendar/app-passwords", { body: { name } }));
      await device.connect({ serverUrl: server, username: email, password: created.secret });
    },
    onSettled: () => {
      void qc.invalidateQueries({ queryKey: deviceKey });
      void qc.invalidateQueries({ queryKey: calendarKeys.all(hid) });
    },
  });
}

export function useDisconnectCalendarDevice() {
  const device = useCalendarDevice();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async () => device?.disconnect(),
    onSettled: () => qc.invalidateQueries({ queryKey: deviceKey }),
  });
}

/** Whether to offer adding calendars here: the device can, Calendar is on, it isn't done. */
export function useCalendarDeviceOffer(): boolean {
  const device = useCalendarDevice();
  const status = useCalendarDeviceStatus();
  const on = useAppEnabled("calendar");
  if (!device || !on) return false;
  return device.kind === "apple" || status.data?.connected === false;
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
