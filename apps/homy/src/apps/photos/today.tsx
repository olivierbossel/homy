import {
  type Photo,
  photoVersion,
  useOnThisDay,
  usePhotoImage,
  usePhotoPreferences,
  usePhotos,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { PhotoPicture } from "@/components/photo-picture";
import { SpaceMark } from "@/components/spaces";
import { TodayEmpty } from "@/components/today-panel";
import { Skeleton } from "@/components/ui/skeleton";

/** Today: photos taken on this day in earlier years (unless the member turned that off), else
 * the latest photos. */
export function PhotosToday() {
  const memories = useOnThisDay();
  const prefs = usePhotoPreferences();
  if (memories.isLoading || prefs.isLoading) return <Skeleton className="h-24 rounded-2xl" />;
  const items = prefs.data?.preferences.on_this_day === false ? [] : (memories.data ?? []);
  return items.length > 0 ? <OnThisDay photos={items} /> : <Latest />;
}

function OnThisDay({ photos }: { photos: Photo[] }) {
  const { t } = useTranslation();
  const year = new Date().getFullYear();
  const byYear = new Map<number, Photo[]>();
  for (const p of photos) {
    const y = new Date(p.taken_at ?? p.created_at).getFullYear();
    byYear.set(y, [...(byYear.get(y) ?? []), p]);
  }
  return (
    <section aria-label={t("photos.onThisDay")} className="grid gap-3">
      <p className="text-sm font-medium">{t("photos.onThisDay")}</p>
      {[...byYear].map(([y, list]) => (
        <div key={y} className="grid gap-1.5">
          <p className="text-xs text-muted-foreground">
            {t("photos.yearsAgo", { count: year - y })}
          </p>
          <div className="grid grid-cols-3 gap-1.5">
            {list.slice(0, 3).map((p) => (
              <Link
                key={p.id}
                to="/photos"
                search={{ open: p.id }}
                aria-label={`${t("photos.yearsAgo", { count: year - y })}: ${p.filename}`}
              >
                <Tile photo={p} />
              </Link>
            ))}
          </div>
        </div>
      ))}
    </section>
  );
}

function Latest() {
  const { t } = useTranslation();
  const photos = usePhotos({ limit: 6 });
  if (photos.isLoading) return <Skeleton className="h-24 rounded-2xl" />;
  const items = photos.data?.items ?? [];
  if (items.length === 0) return <TodayEmpty text={t("photos.emptyTitle")} />;
  return (
    <div className="grid gap-3">
      <p className="text-sm font-medium">{t("photos.latest")}</p>
      <Link to="/photos" className="grid grid-cols-3 gap-1.5" aria-label={t("photos.latest")}>
        {items.map((p) => (
          <Tile key={p.id} photo={p} />
        ))}
      </Link>
    </div>
  );
}

function Tile({ photo }: { photo: Photo }) {
  const img = usePhotoImage(photo.id, true, photoVersion(photo));
  return (
    <span className="relative block aspect-square overflow-hidden rounded-xl">
      <PhotoPicture
        blob={img.data}
        hash={photo.thumbhash}
        fallback={<Skeleton className="size-full rounded-none" />}
      />
      <SpaceMark
        still
        spaceId={photo.space_id}
        className="absolute bottom-1.5 left-1.5 size-6 justify-center rounded-full bg-black/45 text-white"
      />
    </span>
  );
}
