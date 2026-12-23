import { type Photo, usePhotoImage, useVideoUrl } from "@homy/core";
import { ChevronLeft, ChevronRight, Loader2, Pause, Play } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useObjectUrl } from "@/components/file-preview";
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
  photos: Photo[];
  seconds: number;
  videos: boolean;
  sound: boolean;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const list = videos ? photos : photos.filter((p) => p.kind !== "video");
  const [i, setI] = useState(0);
  const [paused, setPaused] = useState(false);
  const photo = list[i];
  const isVideo = photo?.kind === "video";
  const go = (d: number) => setI((n) => (list.length ? (n + d + list.length) % list.length : 0));

  // A photo stays `seconds`; a video moves on when it ends.
  // biome-ignore lint/correctness/useExhaustiveDependencies: restart the timer on each photo
  useEffect(() => {
    if (paused || isVideo || list.length < 2) return;
    const id = setTimeout(() => go(1), seconds * 1000);
    return () => clearTimeout(id);
  }, [i, paused, isVideo, seconds, list.length]);

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent
        aria-label={t("slideshow.title")}
        aria-describedby={undefined}
        className="grid h-dvh max-w-none grid-rows-[minmax(0,1fr)_auto] gap-3 rounded-none border-0 bg-black p-3 text-white sm:max-w-none [&_[data-slot=dialog-close]]:text-white [&_[data-slot=dialog-close]]:hover:bg-white/10"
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
        <div className="grid min-h-0 place-items-center">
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
            {t("slideshow.position", { index: i + 1, count: list.length })}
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
  const full = usePhotoImage(photo.id, false, photo.status);
  const thumb = usePhotoImage(photo.id, true, photo.status);
  const url = useObjectUrl(full.data ?? thumb.data);
  const stream = useVideoUrl(photo.kind === "video" ? photo.id : null);
  const [video, setVideo] = useState<HTMLVideoElement | null>(null);
  useEffect(() => {
    if (!video) return;
    if (paused) video.pause();
    else void video.play().catch(() => {});
  }, [paused, video]);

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
      <Loader2 className="size-6 animate-spin opacity-60" />
    );
  }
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
