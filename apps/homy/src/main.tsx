import {
  CalendarDeviceProvider,
  connectRemote,
  HomyProvider,
  initI18n,
  PhoneBackupProvider,
  useCalendarDeviceSession,
  useHomy,
  usePhoneBackupSession,
  useRememberRemote,
  useSession,
} from "@homy/core";
import { RouterProvider } from "@tanstack/react-router";
import { lazy, StrictMode, Suspense, useEffect } from "react";
import { createRoot } from "react-dom/client";
import { I18nextProvider } from "react-i18next";
import { AppBoundary } from "@/components/crash-screen";
import { ReportProblemDialog } from "@/components/report-problem";
import { Toaster } from "@/components/ui/sonner";
import { TooltipProvider } from "@/components/ui/tooltip";
import { watchKeyboard } from "@/lib/keyboard-inset";
import { initialLanguage, saveLanguage } from "@/lib/language";
import { phoneOffer } from "@/lib/phone-offer";
import { offerReports } from "@/lib/report-toast";
import { initTheme } from "@/lib/theme";
import { detectCalendarDevice } from "@/platform/calendar-device";
import { detectPhone } from "@/platform/phone-backup";
import { problems } from "@/platform/problems";
import { detectRemote, watchNetwork } from "@/platform/remote";
import { allowSavedServer, detectSetup } from "@/platform/setup";
import { webStorage } from "@/platform/storage";
import { router } from "@/router";
import "./index.css";

initTheme();
watchKeyboard();
const language = initialLanguage();
saveLanguage(language);
const i18n = initI18n(language);
offerReports(problems, i18n);
// Dev: the local API. Desktop/mobile apps ask for the address. In a browser, the web app is
// served by the Homy server itself, so its own origin is the API.
const inTauri = "__TAURI_INTERNALS__" in window;
const defaultServer =
  import.meta.env.VITE_HOMY_SERVER ??
  (import.meta.env.DEV ? "http://localhost:8787" : inTauri ? undefined : window.location.origin);

/** Keeps the phone's backup in step with signing in and out. */
function PhoneSession() {
  usePhoneBackupSession();
  return null;
}

/** Signing out removes the Homy calendar account from the phone. */
function CalendarDeviceSession() {
  useCalendarDeviceSession();
  return null;
}

const remote = detectRemote();
const setup = detectSetup();
// A `homy://connect` link opens the setup, which asks before it does anything.
setup?.onLink?.((link) => void router.navigate({ to: "/connect", search: { link } }));

/** Development only, never in a build: simulated devices and members (src/dev). */
const DevTools = import.meta.env.DEV ? lazy(() => import("@/dev/tools")) : null;
/** A tab opened as another member signs in before the app starts. */
const simulated = import.meta.env.DEV
  ? import("@/dev/api")
      .then((m) => m.startSimulation(defaultServer))
      .catch((e) => console.error("Could not open the simulated session:", e))
  : null;

/** Keeps the server's pairing code, and switches between its address and tunnel as needed. */
function RemoteSession() {
  const { session, queryClient } = useHomy();
  const saved = useSession((s) => (s.hydrated && s.token ? s.serverUrl : null));
  useRememberRemote(!!remote);
  useEffect(() => watchNetwork(session, remote), [session]);
  useEffect(() => {
    if (!saved) return;
    void allowSavedServer(saved).then(async (now) => {
      if (!now) return;
      await connectRemote(session, remote);
      // The first requests would wait for an answer that never comes, and keep new ones back.
      await queryClient.cancelQueries();
      await queryClient.invalidateQueries();
    });
  }, [saved, session, queryClient]);
  useEffect(() => phoneOffer.watch(session), [session]);
  return null;
}

const rootEl = document.getElementById("root");
if (!rootEl) throw new Error("missing #root");
const root = createRoot(rootEl);
void Promise.all([detectPhone(), detectCalendarDevice(), simulated]).then(
  ([phone, calendarDevice]) =>
    root.render(
      <StrictMode>
        <I18nextProvider i18n={i18n}>
          <HomyProvider
            storage={webStorage}
            problems={problems}
            defaultServerUrl={defaultServer}
            remote={remote}
            setup={setup}
          >
            <RemoteSession />
            <PhoneBackupProvider adapter={phone}>
              <CalendarDeviceProvider adapter={calendarDevice}>
                <PhoneSession />
                <CalendarDeviceSession />
                <TooltipProvider>
                  <AppBoundary>
                    <RouterProvider router={router} />
                  </AppBoundary>
                  <ReportProblemDialog />
                  {DevTools && (
                    <Suspense fallback={null}>
                      <DevTools />
                    </Suspense>
                  )}
                  <Toaster position="top-center" />
                </TooltipProvider>
              </CalendarDeviceProvider>
            </PhoneBackupProvider>
          </HomyProvider>
        </I18nextProvider>
      </StrictMode>,
    ),
);
