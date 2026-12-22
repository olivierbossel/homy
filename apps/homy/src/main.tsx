import { HomyProvider, initI18n } from "@homy/core";
import { RouterProvider } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { I18nextProvider } from "react-i18next";
import { Toaster } from "@/components/ui/sonner";
import { TooltipProvider } from "@/components/ui/tooltip";
import { initialLanguage, saveLanguage } from "@/lib/language";
import { initTheme } from "@/lib/theme";
import { webStorage } from "@/platform/storage";
import { router } from "@/router";
import "./index.css";

initTheme();
const language = initialLanguage();
saveLanguage(language);
const i18n = initI18n(language);
// Dev: the local API. Desktop/mobile apps ask for the address. In a browser, the web app is
// served by the Homy server itself, so its own origin is the API.
const inTauri = "__TAURI_INTERNALS__" in window;
const defaultServer =
  import.meta.env.VITE_HOMY_SERVER ??
  (import.meta.env.DEV ? "http://localhost:8787" : inTauri ? undefined : window.location.origin);

const rootEl = document.getElementById("root");
if (!rootEl) throw new Error("missing #root");
createRoot(rootEl).render(
  <StrictMode>
    <I18nextProvider i18n={i18n}>
      <HomyProvider storage={webStorage} defaultServerUrl={defaultServer}>
        <TooltipProvider>
          <RouterProvider router={router} />
          <Toaster position="top-center" />
        </TooltipProvider>
      </HomyProvider>
    </I18nextProvider>
  </StrictMode>,
);
