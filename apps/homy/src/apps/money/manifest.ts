import { Wallet } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { InvoicesToday } from "./invoices/today";
import { MoneyPage } from "./page";
import { MONEY_SECTIONS } from "./sections";

export const manifest: AppManifest = {
  id: "money",
  path: "/money",
  sections: MONEY_SECTIONS,
  icon: Wallet,
  Page: MoneyPage,
  dock: true,
  today: { title: "today.toPay", Widget: InvoicesToday, primary: true },
};
