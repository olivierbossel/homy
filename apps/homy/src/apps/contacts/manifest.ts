import { Users } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { ContactsPage } from "./page";

export const manifest: AppManifest = {
  id: "contacts",
  path: "/contacts",
  icon: Users,
  Page: ContactsPage,
};
