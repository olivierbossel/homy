import { create } from "zustand";
import { deviceStorage } from "@/platform/storage";

export type ThemeMode = "light" | "dark" | "system";
const KEY = "homy.theme";

function apply(mode: ThemeMode) {
  const dark =
    mode === "dark" ||
    (mode === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.classList.toggle("dark", dark);
}

export const useTheme = create<{ mode: ThemeMode; setMode: (m: ThemeMode) => void }>((set) => ({
  mode: (deviceStorage.getItem(KEY) as ThemeMode | null) ?? "system",
  setMode: (mode) => {
    deviceStorage.setItem(KEY, mode);
    apply(mode);
    set({ mode });
  },
}));

export function initTheme() {
  apply(useTheme.getState().mode);
  window
    .matchMedia("(prefers-color-scheme: dark)")
    .addEventListener("change", () => apply(useTheme.getState().mode));
}
