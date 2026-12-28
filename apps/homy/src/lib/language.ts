import { type Language, pickLanguage } from "@homy/core";
import { deviceStorage } from "@/platform/storage";

export const LANGUAGE_LABELS: Record<Language, string> = { en: "English", fr: "Français" };

const KEY = "homy.language";

export function initialLanguage(): Language {
  const saved = deviceStorage.getItem(KEY);
  return pickLanguage(saved ? [saved] : navigator.languages);
}

export function saveLanguage(lng: Language) {
  deviceStorage.setItem(KEY, lng);
  document.documentElement.lang = lng;
}
