import { Images } from "lucide-react";
import type { AppManifest } from "@/lib/modules";
import { PhotosPage } from "./page";
import { PhotosToday } from "./today";

export const manifest: AppManifest = {
  id: "photos",
  path: "/photos",
  icon: Images,
  Page: PhotosPage,
  today: { title: "photos.latest", Widget: PhotosToday },
};
