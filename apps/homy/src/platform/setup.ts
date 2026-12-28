import type { FoundServer, ProbeAnswer, SetupAdapter } from "@homy/core";
import { invoke } from "@tauri-apps/api/core";

declare global {
  interface Window {
    /** Stands in for the installed apps' native side, for tests of the web build (e2e/tests/setup.spec.ts). */
    __HOMY_FAKE_SETUP__?: SetupAdapter;
  }
}

const call = <T>(command: string, args?: Record<string, unknown>) =>
  invoke<T>(`plugin:homy-discovery|${command}`, args);

/**
 * Whether the app may reach `url`, or the home network at all. Since Android 17 the member decides;
 * `ask` lets the system put the question, which it does twice at most.
 */
async function mayUse(url?: string, ask = true): Promise<{ allowed: boolean; asked: boolean }> {
  if (!/android/i.test(navigator.userAgent)) return { allowed: true, asked: false };
  return call("network", { url, ask });
}

/**
 * Opened with a server at home and no permission: the phone moved to Android 17 after the setup.
 * Returns whether the member has just allowed it, so that what failed is tried again.
 */
export async function allowSavedServer(url: string): Promise<boolean> {
  if (!("__TAURI_INTERNALS__" in window)) return false;
  const { allowed, asked } = await mayUse(url);
  return allowed && asked;
}

/** The list looks every few seconds, and must not ask as often. */
let askedToLook = false;
async function find(): Promise<FoundServer[] | null> {
  const ask = !askedToLook;
  askedToLook = true;
  if (!(await mayUse(undefined, ask)).allowed) return null;
  return (await call<{ servers: FoundServer[] }>("find")).servers;
}

async function probe(url: string): Promise<ProbeAnswer> {
  if (!(await mayUse(url)).allowed) return { kind: "network_off" };
  return call<ProbeAnswer>("probe", { url });
}

const isPhone = () => /android|iphone|ipad/i.test(navigator.userAgent) || isIpad();
/** An iPad says it is a Mac, but has a touch screen. */
const isIpad = () => /macintosh/i.test(navigator.userAgent) && navigator.maxTouchPoints > 1;

/** The native side of the setup: the home network, the camera, links. None in a browser. */
export function detectSetup(): SetupAdapter | undefined {
  if (window.__HOMY_FAKE_SETUP__) return window.__HOMY_FAKE_SETUP__;
  if (!("__TAURI_INTERNALS__" in window)) return undefined;
  return {
    find,
    probe,
    scan: isPhone() ? scan : undefined,
    onLink,
  };
}

/** The member closes the camera. */
export const STOP_SCAN = "homy:stop-scan";

/** The camera shows behind the page, which steps aside while it scans (`scanning` in index.css). */
async function scan(): Promise<string | null> {
  const scanner = await import("@tauri-apps/plugin-barcode-scanner");
  let allowed = await scanner.checkPermissions();
  if (allowed !== "granted") allowed = await scanner.requestPermissions();
  if (allowed !== "granted") throw new Error("camera");
  const root = document.documentElement;
  root.classList.add("scanning");
  const cancel = () => void scanner.cancel();
  window.addEventListener(STOP_SCAN, cancel, { once: true });
  try {
    const found = await scanner.scan({ windowed: true, formats: [scanner.Format.QRCode] });
    return found.content;
  } catch {
    // Closed by the member.
    return null;
  } finally {
    window.removeEventListener(STOP_SCAN, cancel);
    root.classList.remove("scanning");
  }
}

function onLink(open: (link: string) => void): () => void {
  let stop: (() => void) | undefined;
  let stopped = false;
  const all = (urls: string[] | null) => {
    const link = urls?.find((u) => u.startsWith("homy:"));
    if (link && !stopped) open(link);
  };
  // The app keeps the link it was started with: a reload of the page must not open it again.
  const first = (urls: string[] | null) => {
    const key = `homy.link:${urls?.[0]}`;
    if (!urls || sessionStorage.getItem(key)) return;
    sessionStorage.setItem(key, "1");
    all(urls);
  };
  void import("@tauri-apps/plugin-deep-link").then(async (links) => {
    // The link the app was started with, then those that come while it runs.
    first(await links.getCurrent().catch(() => null));
    const off = await links.onOpenUrl(all);
    if (stopped) off();
    else stop = off;
  });
  return () => {
    stopped = true;
    stop?.();
  };
}
