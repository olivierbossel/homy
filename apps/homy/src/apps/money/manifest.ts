import { Wallet } from "lucide-react";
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
  dock: true,
  today: { title: "today.toPay", Widget: MoneyToday, primary: true },
  preferences: MoneyPreferencesPanel,
};
