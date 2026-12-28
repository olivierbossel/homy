import { type Photo, type PhotoList, photoVersion, usePhotoImage, useVideoUrl } from "@homy/core";
import { ChevronLeft, ChevronRight, Loader2, Pause, Play } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useObjectUrl } from "@/components/file-preview";
import { PhotoPicture } from "@/components/photo-picture";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";

/** The photos one after another, each for `seconds`; a video plays to its end (or is skipped
 * when `videos` is off). It goes round until closed. */
export function Slideshow({
  photos,
  seconds,
  videos,
  sound,
  onClose,
}: {
  photos: PhotoList;
  seconds: number;
  videos: boolean;
  sound: boolean;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const { total, ensure } = photos;
  const count = videos ? total : total - photos.videos;
  // Where we are in the timeline, which way we go, and how many photos that is.
  const [{ i, d: way, at }, setPlace] = useState({ i: 0, d: 1, at: 0 });
  const [paused, setPaused] = useState(false);
  const loaded = photos.photoAt(i);
  const skip = !videos && loaded?.kind === "video" && count > 0;
  const photo = videos || loaded?.kind !== "video" ? loaded : undefined;
  const isVideo = photo?.kind === "video";
  const go = (d: number) =>
    setPlace((p) =>
      count ? { i: (p.i + d + total) % total, d, at: (p.at + d + count) % count } : p,
    );
  useEffect(() => ensure(i - 3, i + 3, "viewer"), [i, ensure]);
  // Videos are left out: on to the next photo the same way.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `i`, for several videos in a row
  useEffect(() => {
    if (skip) setPlace((p) => ({ ...p, i: (p.i + way + total) % total }));
  }, [skip, i, way, total]);

  // A photo stays `seconds`; a video moves on when it ends.
  // biome-ignore lint/correctness/useExhaustiveDependencies: restart the timer on each photo
  useEffect(() => {
    if (paused || !photo || isVideo || count < 2) return;
    const id = setTimeout(() => go(1), seconds * 1000);
    return () => clearTimeout(id);
  }, [photo?.id, paused, isVideo, seconds, count]);

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent
        aria-label={t("slideshow.title")}
        aria-describedby={undefined}
        size="full"
        className="grid grid-rows-[minmax(0,1fr)_auto] gap-3 bg-black p-3 text-white [&_[data-slot=dialog-close]]:text-white [&_[data-slot=dialog-close]]:hover:bg-white/10"
        onKeyDown={(e) => {
          if (e.key === "ArrowLeft") go(-1);
          if (e.key === "ArrowRight") go(1);
          if (e.key === " ") {
            e.preventDefault();
            setPaused((p) => !p);
          }
        }}
      >
        <DialogTitle className="sr-only">{t("slideshow.title")}</DialogTitle>
        <div className="@container-[size] grid min-h-0 place-items-center">
          {photo && (
            <Slide
              key={photo.id}
              photo={photo}
              sound={sound}
              paused={paused}
              onEnded={() => go(1)}
            />
          )}
        </div>
        <div className="flex items-center justify-center gap-2">
          <Button
            variant="ghost"
            size="icon"
            className="size-11 rounded-full text-white hover:bg-white/10 hover:text-white"
            onClick={() => go(-1)}
            aria-label={t("photos.previous")}
          >
            <ChevronLeft />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            className="size-11 rounded-full text-white hover:bg-white/10 hover:text-white"
            onClick={() => setPaused((p) => !p)}
            aria-label={paused ? t("slideshow.resume") : t("slideshow.pause")}
          >
            {paused ? <Play /> : <Pause />}
          </Button>
          <Button
            variant="ghost"
            size="icon"
            className="size-11 rounded-full text-white hover:bg-white/10 hover:text-white"
            onClick={() => go(1)}
            aria-label={t("photos.next")}
          >
            <ChevronRight />
          </Button>
          <span className="ml-2 text-sm text-white/60 tabular-nums" aria-live="polite">
            {t("slideshow.position", { index: at + 1, count })}
          </span>
        </div>
      </DialogContent>
    </Dialog>
  );
}

function Slide({
  photo,
  sound,
  paused,
  onEnded,
}: {
  photo: Photo;
  sound: boolean;
  paused: boolean;
  onEnded: () => void;
}) {
  const full = usePhotoImage(photo.id, false, photoVersion(photo));
  const thumb = usePhotoImage(photo.id, true, photoVersion(photo));
  const blob = full.data ?? thumb.data;
  const url = useObjectUrl(blob);
  const stream = useVideoUrl(photo.kind === "video" ? photo.id : null);
  const [video, setVideo] = useState<HTMLVideoElement | null>(null);
  useEffect(() => {
    if (!video) return;
    if (paused) video.pause();
    else void video.play().catch(() => {});
  }, [paused, video]);

  // As large as the photo will be, so that nothing moves when it arrives.
  const { width, height, thumbhash } = photo;
  const framed =
    width && height && thumbhash ? (
      <div
        className="relative overflow-hidden motion-safe:animate-in motion-safe:fade-in motion-safe:duration-700"
        style={{
          width: `min(100cqw, 100cqh * ${width / height}, ${width}px)`,
          aspectRatio: width / height,
        }}
      >
        <PhotoPicture blob={blob} hash={thumbhash} className="object-contain" />
      </div>
    ) : null;

  if (photo.kind === "video") {
    if (stream.isError) {
      return url ? <img src={url} alt="" className="max-h-full max-w-full object-contain" /> : null;
    }
    return stream.data ? (
      <video
        ref={setVideo}
        src={stream.data}
        poster={url}
        autoPlay={!paused}
        muted={!sound}
        playsInline
        onEnded={onEnded}
        className="max-h-full max-w-full"
      />
    ) : (
      (framed ?? <Loader2 className="size-6 animate-spin opacity-60" />)
    );
  }
  if (framed) return framed;
  return url ? (
    <img
      src={url}
      alt=""
      className="max-h-full max-w-full object-contain motion-safe:animate-in motion-safe:fade-in motion-safe:duration-700"
    />
  ) : (
    <Loader2 className="size-6 animate-spin opacity-60" />
  );
}
