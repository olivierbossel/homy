import { Landmark } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { AccountsPage } from "./page";

export const manifest: AppManifest = {
  id: "accounts",
  path: "/accounts",
  icon: Landmark,
  Page: AccountsPage,
};
