import { ListChecks } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { ChoresPage } from "./page";
import { ChoresPill } from "./today";

export const manifest: AppManifest = {
  id: "chores",
  spaces: "none",
  path: "/chores",
  key: "r",
  icon: ListChecks,
  Page: ChoresPage,
  TodayPill: ChoresPill,
};
