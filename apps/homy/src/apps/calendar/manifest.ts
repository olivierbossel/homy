import { CalendarDays, CalendarPlus } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { CalendarPage } from "./page";
import { CalendarPreferencesPanel, CalendarSettingsPanel } from "./scheduling";
import { CalendarToday } from "./today";

export const manifest: AppManifest = {
  id: "calendar",
  spaces: "merged",
  path: "/calendar",
  key: "c",
  icon: CalendarDays,
  Page: CalendarPage,
  dock: true,
  settings: CalendarSettingsPanel,
  preferences: CalendarPreferencesPanel,
  today: { title: "today.agenda", Widget: CalendarToday },
  create: [{ open: "new", label: "calendar.new", icon: CalendarPlus }],
};
