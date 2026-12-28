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

const isPhone = () => /android|iphone|ipad/i.test(navigator.userAgent) || isIpad();
/** An iPad says it is a Mac, but has a touch screen. */
const isIpad = () => /macintosh/i.test(navigator.userAgent) && navigator.maxTouchPoints > 1;

/** The native side of the setup: the home network, the camera, links. None in a browser. */
export function detectSetup(): SetupAdapter | undefined {
  if (window.__HOMY_FAKE_SETUP__) return window.__HOMY_FAKE_SETUP__;
  if (!("__TAURI_INTERNALS__" in window)) return undefined;
  return {
    find: async () => (await call<{ servers: FoundServer[] }>("find")).servers,
    probe: (url) => call<ProbeAnswer>("probe", { url }),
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
