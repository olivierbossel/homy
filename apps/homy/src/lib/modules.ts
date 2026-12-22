import {
  CalendarDays,
  FileText,
  Inbox,
  Landmark,
  type LucideIcon,
  PiggyBank,
  Receipt,
  Repeat,
  ShoppingBasket,
  Sun,
  Users,
} from "lucide-react";

export interface ModuleDef {
  id: string;
  path: string;
  icon: LucideIcon;
  /** Shown in the mobile dock. */
  dock?: boolean;
}

/** Painted tile background for a module (see `--tile-*` in index.css). */
export const tileStyle = (id: string) => ({ background: `var(--tile-${id})` });

/** Navigation order. Labels come from i18n `nav.<id>`. */
export const modules: ModuleDef[] = [
  { id: "today", path: "/", icon: Sun, dock: true },
  { id: "inbox", path: "/inbox", icon: Inbox, dock: true },
  { id: "invoices", path: "/invoices", icon: Receipt, dock: true },
  { id: "subscriptions", path: "/subscriptions", icon: Repeat },
  { id: "budget", path: "/budget", icon: PiggyBank },
  { id: "accounts", path: "/accounts", icon: Landmark },
  { id: "documents", path: "/documents", icon: FileText },
  { id: "calendar", path: "/calendar", icon: CalendarDays, dock: true },
  { id: "contacts", path: "/contacts", icon: Users },
  { id: "shopping", path: "/shopping", icon: ShoppingBasket },
];
