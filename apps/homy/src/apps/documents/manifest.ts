import { FileText } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { DocumentsPage } from "./page";
import { DocumentPreferencesPanel, DocumentSettingsPanel } from "./settings";

export const manifest: AppManifest = {
  id: "documents",
  spaces: "merged",
  path: "/documents",
  key: "d",
  icon: FileText,
  Page: DocumentsPage,
  settings: DocumentSettingsPanel,
  preferences: DocumentPreferencesPanel,
};
