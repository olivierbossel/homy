import type { SharedInHomy } from "@homy/core";
import {
  BookUser,
  CalendarClock,
  CalendarDays,
  Contact,
  File,
  FileText,
  Folder,
  FolderOpen,
  Image,
  Images,
  Inbox,
  type LucideIcon,
  PiggyBank,
  Receipt,
  Repeat,
  ShoppingCart,
  SquareCheckBig,
  Wallet,
} from "lucide-react";
import type { ShareKind } from "@/components/spaces";
import type { Shareable } from "./store";

/** Everything that can be shared: the items of the spaces, and what is in Files. */
export type ItemKind = ShareKind | "file" | "files_folder";

interface Look {
  icon: LucideIcon;
  /** Where it opens. */
  to: string;
  search?: (item: SharedInHomy) => Record<string, string>;
  /** How it goes by link, besides who sees it in Homy. */
  link?: (item: SharedInHomy) => Pick<Shareable, "link" | "lists" | "todo">;
}

const open = (item: SharedInHomy) => ({ open: item.id });

/** Each kind's icon and place. A new kind of `ShareKind` doesn't compile until it is here. */
export const KINDS: Record<ItemKind, Look> = {
  document: {
    icon: FileText,
    to: "/documents",
    search: open,
    link: (i) => ({ link: { name: i.name, documentId: i.id, editable: i.can_change } }),
  },
  folder: {
    icon: FolderOpen,
    to: "/documents",
    search: (i) => ({ folder: i.id }),
    link: (i) => ({ link: { name: i.name, folderId: i.id, editable: i.can_change } }),
  },
  photo: { icon: Image, to: "/photos", search: open },
  album: {
    icon: Images,
    to: "/photos",
    search: (i) => ({ album: i.id }),
    link: (i) => ({ link: { name: i.name, albumId: i.id, editable: i.can_change } }),
  },
  shopping_list: { icon: ShoppingCart, to: "/shopping", search: open },
  todo_list: {
    icon: SquareCheckBig,
    to: "/todo",
    search: (i) => ({ list: i.id }),
    link: (i) => ({ todo: { id: i.id, name: i.name, editable: i.can_change } }),
  },
  calendar: {
    icon: CalendarDays,
    to: "/calendar",
    link: (i) => ({ lists: { app: "calendar", ids: [i.id] } }),
  },
  event: { icon: CalendarClock, to: "/calendar", search: open },
  address_book: {
    icon: BookUser,
    to: "/contacts",
    link: (i) => ({ lists: { app: "contacts", ids: [i.id] } }),
  },
  contact: { icon: Contact, to: "/contacts", search: open },
  account: { icon: Wallet, to: "/money/accounts", search: open },
  goal: { icon: PiggyBank, to: "/money/goals" },
  invoice: { icon: Receipt, to: "/money/bills", search: open },
  subscription: { icon: Repeat, to: "/money/recurring", search: open },
  inbox_item: { icon: Inbox, to: "/inbox" },
  file: {
    icon: File,
    to: "/files",
    search: (i) => ({ reveal: i.path ?? "" }),
    link: (i) => ({
      link: { name: i.name, path: i.path ?? "", folder: false, editable: i.can_change },
    }),
  },
  files_folder: {
    icon: Folder,
    to: "/files",
    search: (i) => ({ path: i.path ?? "" }),
    link: (i) => ({
      link: { name: i.name, path: i.path ?? "", folder: true, editable: i.can_change },
    }),
  },
};

export const isItemKind = (kind: unknown): kind is ItemKind =>
  typeof kind === "string" && Object.hasOwn(KINDS, kind);
