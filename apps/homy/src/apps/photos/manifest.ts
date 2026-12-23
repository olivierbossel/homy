import { Images } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { PhotosPage } from "./page";
import { PhotoSettingsPanel } from "./settings";
import { PhotosToday } from "./today";

export const manifest: AppManifest = {
  id: "photos",
  path: "/photos",
  icon: Images,
  Page: PhotosPage,
  today: { title: "photos.today", Widget: PhotosToday },
  settings: PhotoSettingsPanel,
};
