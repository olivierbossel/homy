import { FolderPlus, ImagePlus, Images } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { PhotosPage } from "./page";
import { PhotoPreferencesPanel } from "./preferences";
import { PhotoSettingsPanel } from "./settings";
import { PhotosToday } from "./today";

export const manifest: AppManifest = {
  id: "photos",
  spaces: "merged",
  path: "/photos",
  items: true,
  key: "p",
  icon: Images,
  Page: PhotosPage,
  today: { title: "photos.today", Widget: PhotosToday },
  settings: PhotoSettingsPanel,
  preferences: PhotoPreferencesPanel,
  create: [
    { open: "upload", label: "photos.upload", icon: ImagePlus },
    { open: "new-album", label: "photos.newAlbum", icon: FolderPlus },
  ],
};
