import { APP_IDS, createProblems } from "@homy/core";
import { router } from "@/router";
import { platform } from "./os";
import { webStorage } from "./storage";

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
