import { PiggyBank } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { BudgetPage } from "./page";
import { BudgetToday } from "./today";

export const manifest: AppManifest = {
  id: "budget",
  path: "/budget",
  icon: PiggyBank,
  Page: BudgetPage,
  today: { title: "budget.thisMonth", Widget: BudgetToday },
};
