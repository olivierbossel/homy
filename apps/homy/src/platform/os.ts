import type { AppInfo } from "@homy/core";

/** Where the app runs: a browser, or one of Homy's own apps. */
export function platform(): AppInfo["platform"] {
  if (!("__TAURI_INTERNALS__" in window)) return "web";
  if (/android/i.test(navigator.userAgent)) return "android";
  // An iPad says it is a Mac, one with a touch screen.
  if (/iphone|ipad/i.test(navigator.userAgent) || navigator.maxTouchPoints > 1) return "ios";
  return "desktop";
}
