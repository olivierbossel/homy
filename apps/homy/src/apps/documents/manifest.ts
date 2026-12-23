import { FileText } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { DocumentsPage } from "./page";
import { DocumentSettingsPanel } from "./settings";

export const manifest: AppManifest = {
  id: "documents",
  path: "/documents",
  icon: FileText,
  Page: DocumentsPage,
  settings: DocumentSettingsPanel,
};
