import { ListPlus, ShoppingBasket } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { ShoppingPage } from "./page";
import { ShoppingPill } from "./today";

export const manifest: AppManifest = {
  id: "shopping",
  spaces: "merged",
  path: "/shopping",
  key: "s",
  icon: ShoppingBasket,
  Page: ShoppingPage,
  TodayPill: ShoppingPill,
  create: [{ open: "new", label: "shopping.newList", icon: ListPlus }],
};
