import {
  type Photo,
  useOnThisDay,
  usePhotoImage,
  usePhotoPreferences,
  usePhotos,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { useObjectUrl } from "@/components/file-preview";
import { TodayEmpty } from "@/components/today-panel";
import { Skeleton } from "@/components/ui/skeleton";

/** Today: photos taken on this day in earlier years (unless the member turned that off), else
 * the latest Family photos. */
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
                <Tile id={p.id} status={p.status} />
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
  const photos = usePhotos({ space: "family", limit: 6 });
  if (photos.isLoading) return <Skeleton className="h-24 rounded-2xl" />;
  const items = photos.data?.items ?? [];
  if (items.length === 0) return <TodayEmpty text={t("photos.emptyTitle")} />;
  return (
    <div className="grid gap-3">
      <p className="text-sm font-medium">{t("photos.latest")}</p>
      <Link to="/photos" className="grid grid-cols-3 gap-1.5" aria-label={t("photos.latest")}>
        {items.map((p) => (
          <Tile key={p.id} id={p.id} status={p.status} />
        ))}
      </Link>
    </div>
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
