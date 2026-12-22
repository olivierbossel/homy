import { usePhotoImage, usePhotos } from "@homy/core";
import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { useObjectUrl } from "@/components/file-preview";
import { TodayEmpty } from "@/components/today-panel";
import { Skeleton } from "@/components/ui/skeleton";

/** Today: the latest Family photos. */
export function PhotosToday() {
  const { t } = useTranslation();
  const photos = usePhotos({ space: "family", limit: 6 });
  if (photos.isLoading) return <Skeleton className="h-24 rounded-2xl" />;
  const items = photos.data?.items ?? [];
  if (items.length === 0) return <TodayEmpty text={t("photos.emptyTitle")} />;
  return (
    <Link to="/photos" className="grid grid-cols-3 gap-1.5" aria-label={t("nav.photos")}>
      {items.map((p) => (
        <Tile key={p.id} id={p.id} status={p.status} />
      ))}
    </Link>
  );
}

function Tile({ id, status }: { id: string; status: string }) {
  const url = useObjectUrl(usePhotoImage(id, true, status).data);
  return url ? (
    <img src={url} alt="" className="aspect-square w-full rounded-xl object-cover" />
  ) : (
    <Skeleton className="aspect-square rounded-xl" />
  );
}
