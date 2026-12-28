import { Landmark, Receipt, Repeat, Split, Target, Wallet } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { MoneyPage } from "./page";
import { MoneyPreferencesPanel } from "./preferences";
import { MONEY_SECTIONS, MONEY_SPACES } from "./sections";
import { MoneyToday } from "./today";

export const manifest: AppManifest = {
  id: "money",
  spaces: MONEY_SPACES,
  path: "/money",
  key: "m",
  sections: MONEY_SECTIONS,
  icon: Wallet,
  Page: MoneyPage,
  today: { title: "today.toPay", Widget: MoneyToday, primary: true },
  preferences: MoneyPreferencesPanel,
  sectionLabels: "money.section.",
  create: [
    { open: "new", label: "invoices.new", icon: Receipt, path: "/money/bills" },
    { open: "new", label: "subs.new", icon: Repeat, path: "/money/recurring" },
    { open: "new", label: "accounts.new", icon: Landmark, path: "/money/accounts" },
    { open: "new", label: "planning.goals.new", icon: Target, path: "/money/goals" },
    { open: "new", label: "planning.shared.add", icon: Split, path: "/money/shared" },
  ],
};
