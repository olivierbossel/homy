import { Repeat } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { SubscriptionsPage } from "./page";

export const manifest: AppManifest = {
  id: "subscriptions",
  path: "/subscriptions",
  icon: Repeat,
  Page: SubscriptionsPage,
};
