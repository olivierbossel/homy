import { FileText, ScanLine, Upload } from "lucide-react";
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
  create: [
    { open: "upload", label: "palette.addDocuments", pageLabel: "docs.upload", icon: Upload },
    { open: "scan", label: "docs.scan.title", pageLabel: "docs.scan.open", icon: ScanLine },
  ],
};
