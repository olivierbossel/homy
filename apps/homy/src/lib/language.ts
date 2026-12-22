import { type Language, pickLanguage } from "@homy/core";

const KEY = "homy.language";

export function initialLanguage(): Language {
  const saved = localStorage.getItem(KEY);
  return pickLanguage(saved ? [saved] : navigator.languages);
}

export function saveLanguage(lng: Language) {
  localStorage.setItem(KEY, lng);
  document.documentElement.lang = lng;
}
