import type { CalendarDeviceAdapter, CalendarDeviceStatus } from "@homy/core";
import { invoke } from "@tauri-apps/api/core";

declare global {
  interface Window {
    /** A stand-in for tests of the web build (see e2e/tests/calendar-device.spec.ts). */
    __HOMY_FAKE_CALENDAR_DEVICE__?: CalendarDeviceAdapter;
  }
}

const call = <T>(command: string, args?: Record<string, unknown>) =>
  invoke<T>(`plugin:homy-calendar|${command}`, args);

/** Android: the native `homy-calendar` plugin (a system account with a sync adapter). */
const android: CalendarDeviceAdapter = {
  kind: "android",
  name: async () => (await call<CalendarDeviceStatus>("status")).device ?? "Android",
  status: () => call<CalendarDeviceStatus>("status"),
  connect: async (config) => {
    await call("connect", { ...config });
  },
  disconnect: () => call("disconnect"),
  sync: async () => (await call<{ started: boolean }>("sync")).started,
  open: async () => {},
};

function appleDevice(): string | null {
  const ua = navigator.userAgent;
  if (/iPhone/.test(ua)) return "iPhone";
  if (/iPad/.test(ua)) return "iPad";
  // iPadOS reports itself as a Mac; a touch screen tells them apart.
  if (/Macintosh/.test(ua)) return navigator.maxTouchPoints > 1 ? "iPad" : "Mac";
  return null;
}

/** iPhone, iPad and Mac: a configuration profile the system installs. */
function apple(device: string, inTauri: boolean): CalendarDeviceAdapter {
  return {
    kind: "apple",
    name: async () => device,
    status: async () => ({ connected: false }),
    connect: async () => {},
    disconnect: async () => {},
    sync: async () => false,
    open: async (url) => {
      if (inTauri) {
        const { openUrl } = await import("@tauri-apps/plugin-opener");
        await openUrl(url);
      } else {
        window.location.assign(url);
      }
    },
  };
}

/** How this device adds Homy calendars to its own calendar; null where it can't. */
export async function detectCalendarDevice(): Promise<CalendarDeviceAdapter | null> {
  if (window.__HOMY_FAKE_CALENDAR_DEVICE__) return window.__HOMY_FAKE_CALENDAR_DEVICE__;
  const inTauri = "__TAURI_INTERNALS__" in window;
  if (inTauri) {
    try {
      // Only Android has the native side; elsewhere the command doesn't exist.
      await android.status();
      return android;
    } catch {
      // Not Android.
    }
  }
  const device = appleDevice();
  return device ? apple(device, inTauri) : null;
}
