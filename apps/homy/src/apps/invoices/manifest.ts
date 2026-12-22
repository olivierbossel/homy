import { Receipt } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { InvoicesPage } from "./page";
import { InvoicesToday } from "./today";

export const manifest: AppManifest = {
  id: "invoices",
  path: "/invoices",
  icon: Receipt,
  Page: InvoicesPage,
  dock: true,
  today: { title: "today.toPay", Widget: InvoicesToday, primary: true },
};
