import { UserPlus, Users } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { ContactsPage } from "./page";

export const manifest: AppManifest = {
  id: "contacts",
  spaces: "merged",
  path: "/contacts",
  key: "o",
  icon: Users,
  Page: ContactsPage,
  create: [{ open: "new", label: "contacts.new", icon: UserPlus }],
};
