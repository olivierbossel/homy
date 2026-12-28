import { initI18n } from "@homy/core";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { I18nextProvider } from "react-i18next";
import { Toaster } from "@/components/ui/sonner";
import { TooltipProvider } from "@/components/ui/tooltip";
import { initialLanguage, saveLanguage } from "@/lib/language";
import { initTheme } from "@/lib/theme";
import { App } from "./app";
import "./index.css";

initTheme();
const language = initialLanguage();
saveLanguage(language);

const root = document.getElementById("root");
if (!root) throw new Error("missing #root");
createRoot(root).render(
  <StrictMode>
    <I18nextProvider i18n={initI18n(language)}>
      <TooltipProvider>
        <App />
        <Toaster position="top-center" />
      </TooltipProvider>
    </I18nextProvider>
  </StrictMode>,
);
