import { ShoppingBasket } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { ShoppingPage } from "./page";
import { ShoppingPill } from "./today";

export const manifest: AppManifest = {
  id: "shopping",
  path: "/shopping",
  icon: ShoppingBasket,
  Page: ShoppingPage,
  TodayPill: ShoppingPill,
};
