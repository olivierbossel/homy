import { ListChecks } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { ChoresPage } from "./page";
import { ChoresPill } from "./today";

export const manifest: AppManifest = {
  id: "chores",
  path: "/chores",
  icon: ListChecks,
  Page: ChoresPage,
  TodayPill: ChoresPill,
};
