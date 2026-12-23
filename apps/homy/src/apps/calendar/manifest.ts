import { CalendarDays } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { CalendarPage } from "./page";
import { CalendarSettingsPanel } from "./scheduling";
import { CalendarToday } from "./today";

export const manifest: AppManifest = {
  id: "calendar",
  path: "/calendar",
  icon: CalendarDays,
  Page: CalendarPage,
  dock: true,
  settings: CalendarSettingsPanel,
  today: { title: "today.agenda", Widget: CalendarToday },
};
