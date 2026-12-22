import i18next, { type i18n } from "i18next";
import { initReactI18next } from "react-i18next";
import { en } from "./en";
import { fr } from "./fr";

export const languages = ["en", "fr"] as const;
export type Language = (typeof languages)[number];

export function pickLanguage(preferred: readonly string[]): Language {
  for (const tag of preferred) {
    const base = tag.toLowerCase().split("-")[0];
    if ((languages as readonly string[]).includes(base ?? "")) return base as Language;
  }
  return "en";
}

/** Initialise i18next for React. Platforms pass the device language. */
export function initI18n(lng: Language): i18n {
  const instance = i18next.createInstance();
  void instance.use(initReactI18next).init({
    lng,
    fallbackLng: "en",
    resources: { en: { translation: en }, fr: { translation: fr } },
    interpolation: { escapeValue: false },
    returnNull: false,
  });
  return instance;
}

export { en, fr };
