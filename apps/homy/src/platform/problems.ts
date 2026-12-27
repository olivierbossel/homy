import { APP_IDS, type AppInfo, createProblems } from "@homy/core";
import { router } from "@/router";
import { webStorage } from "./storage";

function platform(): AppInfo["platform"] {
  if (!("__TAURI_INTERNALS__" in window)) return "web";
  if (/android/i.test(navigator.userAgent)) return "android";
  // An iPad says it is a Mac, one with a touch screen.
  if (/iphone|ipad/i.test(navigator.userAgent) || navigator.maxTouchPoints > 1) return "ios";
  return "desktop";
}

/** What breaks in the app, sent to the server's logs. */
export const problems = createProblems(
  {
    version: import.meta.env.VITE_APP_VERSION,
    platform: platform(),
    screen: () => {
      const path = router.state.matches.at(-1)?.fullPath || null;
      const first = path?.split("/")[1];
      return { path, app: APP_IDS.find((id) => id === first) ?? null };
    },
  },
  webStorage,
);

window.addEventListener("error", (e) => problems.capture("error", e.error ?? e.message));
window.addEventListener("unhandledrejection", (e) => problems.capture("rejection", e.reason));
