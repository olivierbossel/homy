import {
  type Album,
  albumTrail,
  downloadName,
  editablePhoto,
  formatDuration,
  type Photo,
  type PhotoList,
  type PhotoPreferences,
  photoVersion,
  useCanEditPhoto,
  useDownloadPhoto,
  usePhotoImage,
  useRemoveFromAlbum,
  useVideoUrl,
} from "@homy/core";
import {
  ChevronLeft,
  ChevronRight,
  Download,
  FolderMinus,
  Info,
  Loader2,
  type LucideIcon,
  Pencil,
  Radio,
  Share2,
  Trash2,
} from "lucide-react";
import {
  type ComponentProps,
  type CSSProperties,
  type TouchEvent,
  useEffect,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { openEditor } from "@/components/editor/store";
import { useObjectUrl } from "@/components/file-preview";
import { PhotoPicture } from "@/components/photo-picture";
import { ShareDialog, SpaceMark } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  Sheet,
  SheetClose,
  SheetContent,
  SheetDescription,
  SheetTitle,
} from "@/components/ui/sheet";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { errorMessage } from "@/lib/errors";
import { useMedia } from "@/lib/media";
import { useLeaving } from "@/lib/motion";
import { cn } from "@/lib/utils";
import { PhotoInsights } from "./insights";

/** How far a finger takes the photo down to close it, or aside for another one. */
const CLOSE_AT = 100;
const TURN_AT = 60;
/** How long one photo takes to give its place to another, in ms: `--move-in`, and a frame or two. */
const TURN_MS = 340;

/**
 * The open photo: nothing but the photo, as large as the window lets it be, over the dimmed page.
 * What can be done with it is on its top right corner; its details are in a drawer on the right,
 * which makes the photo smaller instead of covering it (over it on a phone). A click beside the
 * photo, Esc or a swipe down closes it; a swipe left or right goes to the next or previous one.
 */
export function PhotoViewer({
  photos,
  index,
  album,
  albums,
  prefs,
  onIndex,
  onClose,
  onDelete,
  onPerson,
}: {
  photos: PhotoList;
  index: number | null;
  album?: Album;
  albums: Album[];
  prefs?: PhotoPreferences;
  onIndex: (i: number) => void;
  onClose: () => void;
  /** Asks first, over the photo. */
  onDelete: (id: string) => void;
  onPerson: (personId: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const phone = !useMedia("(min-width: 48rem)");
  const open = index != null && index < photos.total;
  const current = open ? photos.photoAt(index) : undefined;
  // The photo stays in its place while the viewer fades out.
  const [last, setLast] = useState(current);
  if (current && current !== last) setLast(current);
  const at = useRef(index);
  useEffect(() => {
    if (index != null) at.current = index;
  }, [index]);
  const photo = open ? current : last;

  const full = usePhotoImage(photo?.id ?? null, false, photo && photoVersion(photo));
  // The size the file really has, for photos whose size Homy doesn't know.
  const [real, setReal] = useState<Record<string, number>>({});
  const ratioOf = (p?: Photo) =>
    p?.width && p.height ? p.width / p.height : ((p && real[p.id]) ?? 4 / 3);
  const ratio = ratioOf(photo);
  const turn = useTurn(photo, index);
  // Always in the same order, whichever leaves: an element that changes place in the page would
  // start its motion again, and stop its video.
  const layers = turn.leaving
    ? [turn.leaving, photo].sort((a, b) => (a?.id ?? "").localeCompare(b?.id ?? ""))
    : [photo];

  const canEdit = useCanEditPhoto();
  const remove = useRemoveFromAlbum();
  const [sharing, setSharing] = useState<Photo | null>(null);
  // A finger already moves the photo: the next one follows it, from the edge of the frame.
  const [swiped, setSwiped] = useState(false);
  const go = (d: number, bySwipe = false) => {
    if (index == null) return;
    const next = index + d;
    if (next < 0 || next >= photos.total) return;
    setSwiped(bySwipe);
    onIndex(next);
  };
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const when = photo
    ? new Date(photo.taken_at ?? photo.created_at).toLocaleString(i18n.language, {
        dateStyle: "long",
        timeStyle: photo.taken_at ? "short" : undefined,
      })
    : "";
  const dated = t(photo?.taken_at ? "photos.taken" : "photos.added", { date: when });

  // On a phone the drawer covers the photo: it only opens when asked.
  const wanted = !phone && (prefs?.details ?? false);
  const [details, setDetails] = useState(wanted);
  useEffect(() => setDetails(wanted), [wanted]);
  useEffect(() => {
    if (!open && phone) setDetails(false);
  }, [open, phone]);
  const drawer = useLeaving(details && !phone ? true : null);

  const fetchFile = useDownloadPhoto();
  const download = async () => {
    if (!photo) return;
    try {
      const compatible = prefs?.download === "compatible";
      const blob = await fetchFile(photo.id, compatible);
      const href = URL.createObjectURL(blob);
      const name = compatible ? downloadName(photo.filename, blob.type) : photo.filename;
      Object.assign(document.createElement("a"), { href, download: name }).click();
      setTimeout(() => URL.revokeObjectURL(href), 1000);
    } catch (e) {
      onError(e);
    }
  };

  const frame = useRef<HTMLDivElement>(null);
  const swipe = useSwipe(frame, {
    onClose,
    onTurn: (d) => go(d, true),
    has: (d) => index != null && index + d >= 0 && index + d < photos.total,
  });

  const about = photo && (
    <PhotoDetails photo={photo} albums={albums} dated={dated} onPerson={onPerson} />
  );
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent
        showCloseButton={false}
        overlayClassName="bg-black/60"
        size="full"
        className="flex"
        onOpenAutoFocus={(e) => {
          // The photo first, with no button singled out. The arrows work from here.
          e.preventDefault();
          (e.currentTarget as HTMLElement).focus();
        }}
        onCloseAutoFocus={(e) => {
          // Back on the photo in the grid, wherever the arrows went.
          e.preventDefault();
          if (at.current != null)
            document
              .querySelector<HTMLElement>(`main li[data-index="${at.current}"] button`)
              ?.focus();
        }}
        onKeyDown={(e) => {
          // Not the arrows of a dialog or a card opened from here.
          if (!e.currentTarget.contains(e.target as Node)) return;
          if (e.key === "ArrowLeft") go(-1);
          if (e.key === "ArrowRight") go(1);
        }}
      >
        <DialogTitle className="sr-only">{dated}</DialogTitle>
        <DialogDescription className="sr-only">{photo?.filename}</DialogDescription>
        {/* biome-ignore lint/a11y/noStaticElementInteractions lint/a11y/useKeyWithClickEvents: the backdrop; Esc is its keyboard path */}
        <div
          data-testid="photo-backdrop"
          className="min-w-0 flex-1 touch-pinch-zoom md:p-6"
          onClick={(e) => {
            // Beside the photo, not on it.
            if (!frame.current?.contains(e.target as Node)) onClose();
          }}
          {...swipe}
        >
          <div className="@container-[size] grid size-full place-items-center">
            <div
              ref={frame}
              data-testid="photo-frame"
              data-turning={turn.leaving ? "" : undefined}
              className="photo-frame relative isolate overflow-hidden bg-white/5 md:rounded-2xl"
              style={
                {
                  ...sized(ratio),
                  "--turn": turn.way,
                  "--turn-by": swiped ? "100cqw" : "4rem",
                } as CSSProperties
              }
            >
              {layers.map((p) => {
                const leaving = !!p && p === turn.leaving;
                return (
                  <div
                    // The same element while it shows and while it leaves: it moves on from where it is.
                    key={p?.id ?? "waiting"}
                    data-testid="photo-layer"
                    data-leaving={leaving || undefined}
                    data-entering={(!leaving && !!turn.leaving) || undefined}
                    inert={leaving}
                    className="photo-layer moves"
                    style={sized(ratioOf(p))}
                  >
                    <Shown
                      photo={p}
                      leaving={leaving}
                      prefs={prefs}
                      onMeasure={(r) => p && setReal((all) => ({ ...all, [p.id]: r }))}
                    />
                  </div>
                );
              })}
              {index != null && index > 0 && (
                <OverPhoto
                  icon={ChevronLeft}
                  label={t("photos.previous")}
                  className="absolute top-1/2 left-3 -translate-y-1/2"
                  onClick={() => go(-1)}
                />
              )}
              {index != null && index < photos.total - 1 && (
                <OverPhoto
                  icon={ChevronRight}
                  label={t("photos.next")}
                  className="absolute top-1/2 right-3 -translate-y-1/2"
                  onClick={() => go(1)}
                />
              )}
              {photo && (
                <div className="absolute top-3 right-3 flex gap-1.5">
                  {canEdit(photo) && (
                    <OverPhoto
                      icon={Pencil}
                      label={t("editor.edit")}
                      onClick={() => openEditor(editablePhoto(photo))}
                    />
                  )}
                  {!photo.awaiting_approval && (
                    <OverPhoto
                      icon={Share2}
                      label={t("spaces.share")}
                      onClick={() => setSharing(photo)}
                    />
                  )}
                  <OverPhoto
                    icon={Info}
                    label={t("photoPrefs.detailsButton")}
                    aria-pressed={details}
                    onClick={() => setDetails((d) => !d)}
                  />
                  <OverPhoto
                    icon={Download}
                    label={t("photos.download")}
                    disabled={!full.data && !full.isError}
                    onClick={download}
                  />
                  {album && (
                    <OverPhoto
                      icon={FolderMinus}
                      label={t("photos.removeFromAlbum")}
                      onClick={() =>
                        remove.mutate(
                          { id: album.id, photo_id: photo.id },
                          { onSuccess: onClose, onError },
                        )
                      }
                    />
                  )}
                  <OverPhoto
                    icon={Trash2}
                    label={t("photos.delete")}
                    onClick={() => onDelete(photo.id)}
                  />
                </div>
              )}
            </div>
          </div>
        </div>
        {drawer.value && (
          <aside
            aria-label={t("photoPrefs.detailsButton")}
            data-leaving={drawer.leaving || undefined}
            inert={drawer.leaving}
            className={cn(
              "makes-room h-full shrink-0 overflow-hidden",
              drawer.leaving ? "w-0" : "w-91 motion-safe:starting:w-0",
            )}
          >
            {/* Floats like every drawer (`SheetContent`), but beside the photo. */}
            <div className="h-full w-91 py-3 pr-3">
              <div
                data-slot="sheet-content"
                className="h-full overflow-y-auto rounded-3xl bg-popover p-6 ring-1 ring-foreground/10"
              >
                {about}
              </div>
            </div>
          </aside>
        )}
        {phone && (
          <Sheet open={details} onOpenChange={setDetails}>
            <SheetContent showCloseButton={false} className="overflow-y-auto p-6">
              <SheetTitle className="sr-only">{t("photoPrefs.detailsButton")}</SheetTitle>
              <SheetDescription className="sr-only">{photo?.filename}</SheetDescription>
              {about}
              <SheetClose className="sr-only">{t("photos.close")}</SheetClose>
            </SheetContent>
          </Sheet>
        )}
        {/* Nothing to see: screen readers on a touch screen have neither Esc nor the swipe. */}
        <DialogClose className="sr-only">{t("photos.close")}</DialogClose>
        {sharing && (
          <ShareDialog
            item={{
              kind: "photo",
              id: sharing.id,
              name: sharing.filename,
              spaceId: sharing.space_id,
            }}
            onClose={() => setSharing(null)}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}

/** As large as the window lets a photo of this shape be. */
const sized = (ratio: number): CSSProperties => ({
  width: `min(100cqw, 100cqh * ${ratio})`,
  height: `min(100cqh, 100cqw / ${ratio})`,
});

/**
 * The photo that gives its place to another one, for as long as that takes, and which way: 1 to the
 * next, -1 to the previous, 0 when the photo changed in its place (the one before was deleted).
 * Nothing leaves when the viewer opens or closes, nor with reduced motion.
 */
function useTurn(photo: Photo | undefined, index: number | null) {
  const still = useMedia("(prefers-reduced-motion: reduce)");
  const [seen, setSeen] = useState({ photo, index });
  const [turn, setTurn] = useState<{ leaving: Photo | null; way: number }>({
    leaving: null,
    way: 0,
  });
  if (photo !== seen.photo || index !== seen.index) {
    setSeen({ photo, index });
    if (index == null || seen.index == null) setTurn({ leaving: null, way: 0 });
    else if (seen.photo && photo?.id !== seen.photo.id)
      setTurn({ leaving: seen.photo, way: Math.sign(index - seen.index) });
    // Back before it was gone.
    else if (photo && photo.id === turn.leaving?.id) setTurn({ leaving: null, way: 0 });
  }
  const { leaving } = turn;
  useEffect(() => {
    if (!leaving) return;
    const timer = setTimeout(() => setTurn((now) => ({ ...now, leaving: null })), TURN_MS);
    return () => clearTimeout(timer);
  }, [leaving]);
  return still ? { leaving: null, way: 0 } : turn;
}

/** The photo itself, or the video, in its place in the frame. */
function Shown({
  photo,
  leaving,
  prefs,
  onMeasure,
}: {
  photo: Photo | undefined;
  leaving: boolean;
  prefs?: PhotoPreferences;
  onMeasure: (ratio: number) => void;
}) {
  const { t } = useTranslation();
  const full = usePhotoImage(photo?.id ?? null, false, photo && photoVersion(photo));
  const thumb = usePhotoImage(photo?.id ?? null, true, photo && photoVersion(photo));
  const blob = full.data ?? thumb.data;
  const poster = useObjectUrl(photo?.kind === "video" ? blob : undefined);
  const moving = photo?.kind === "video" || photo?.kind === "live";
  const stream = useVideoUrl(moving && photo ? photo.id : null);
  const measured = (width: number, height: number) => {
    if (width && height) onMeasure(width / height);
  };
  // A video that leaves is silent at once, and plays again if the member comes back to it.
  const video = useRef<HTMLVideoElement>(null);
  const left = useRef(false);
  useEffect(() => {
    if (leaving) video.current?.pause();
    else if (left.current) void video.current?.play().catch(() => {});
    left.current = leaving;
  }, [leaving]);

  if (photo?.kind === "video") {
    if (stream.data)
      return (
        <video
          ref={video}
          src={stream.data}
          poster={poster}
          controls
          autoPlay
          muted={!prefs?.video_sound}
          playsInline
          onLoadedMetadata={(e) =>
            measured(e.currentTarget.videoWidth, e.currentTarget.videoHeight)
          }
          className="size-full object-contain"
        />
      );
    if (stream.isError)
      return (
        <p className="grid size-full place-items-center bg-neutral-900 p-6 text-center text-sm text-white/80">
          {t("photos.cantPlay")}
        </p>
      );
    return (
      <>
        <PhotoPicture blob={blob} hash={photo.thumbhash} />
        <Waiting />
      </>
    );
  }
  if (photo?.kind === "live" && blob)
    return (
      <LivePhoto
        still={blob}
        hash={photo.thumbhash}
        motion={stream.data}
        mode={prefs?.live ?? "hover"}
      />
    );
  return (
    <PhotoPicture
      blob={blob}
      hash={photo?.thumbhash}
      fallback={<Waiting />}
      onLoad={(img) => full.data && measured(img.naturalWidth, img.naturalHeight)}
      className="object-contain"
    />
  );
}

const Waiting = () => (
  <div className="absolute inset-0 grid place-items-center text-white">
    <Loader2 className="size-6 animate-spin opacity-60" />
  </div>
);

/** A round button on the photo, readable on any picture. */
function OverPhoto({
  icon: Icon,
  label,
  className,
  ...props
}: { icon: LucideIcon; label: string } & Omit<ComponentProps<typeof Button>, "children">) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          variant="ghost"
          size="icon"
          aria-label={label}
          className={cn(
            "rounded-full bg-black/45 text-white backdrop-blur-sm hover:bg-black/65 hover:text-white aria-pressed:bg-white aria-pressed:text-black",
            className,
          )}
          {...props}
        >
          <Icon />
        </Button>
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  );
}

/** What Homy knows of a photo, in the drawer. */
function PhotoDetails({
  photo,
  albums,
  dated,
  onPerson,
}: {
  photo: Photo;
  albums: Album[];
  dated: string;
  onPerson: (personId: string) => void;
}) {
  const { t } = useTranslation();
  const facts = [
    photo.awaiting_approval && t("spaces.awaiting"),
    photo.width && photo.height && `${photo.width} × ${photo.height}`,
    photo.kind === "video" && photo.duration_ms != null && formatDuration(photo.duration_ms),
    photo.home_album_id &&
      albumTrail(albums, photo.home_album_id)
        .map((a) => a.name)
        .join(" › "),
  ].filter(Boolean) as string[];
  return (
    <div className="grid content-start gap-5">
      <div className="grid gap-1">
        <p className="text-base font-medium">{dated}</p>
        <p className="break-all text-muted-foreground">{photo.filename}</p>
        {facts.map((f) => (
          <p key={f} className="text-muted-foreground tabular-nums">
            {f}
          </p>
        ))}
        <SpaceMark
          name
          spaceId={photo.space_id}
          item={
            photo.awaiting_approval
              ? undefined
              : { kind: "photo", id: photo.id, name: photo.filename }
          }
          className="justify-self-start"
        />
      </div>
      <PhotoInsights photo={photo} onPerson={onPerson} />
    </div>
  );
}

/**
 * The photo follows a finger: down closes it, left and right turn to the next and the previous one,
 * which comes in from that side (`photo-layer`). Not far enough, it goes back to its place.
 */
function useSwipe(
  frame: React.RefObject<HTMLElement | null>,
  {
    onClose,
    onTurn,
    has,
  }: { onClose: () => void; onTurn: (d: 1 | -1) => void; has: (d: 1 | -1) => boolean },
) {
  const from = useRef<{ x: number; y: number; at: number; way?: "down" | "aside" } | null>(null);
  const put = (x: number, y: number, back = false) => {
    const el = frame.current;
    if (!el) return;
    el.classList.toggle("moves", back);
    el.style.translate = x || y ? `${x}px ${y}px` : "";
    el.style.opacity = y ? String(Math.max(0.4, 1 - y / 600)) : "";
  };
  const cancel = () => {
    if (from.current?.way) put(0, 0, true);
    from.current = null;
  };
  const turn = (d: 1 | -1) => {
    from.current = null;
    onTurn(d);
    // The frame comes back while one photo pushes the other out of it.
    put(0, 0, true);
  };
  return {
    onTouchStart: (e: TouchEvent) => {
      const one = e.touches[0];
      // Two fingers zoom, and one moves around a zoomed page.
      if (!one || e.touches.length > 1 || (window.visualViewport?.scale ?? 1) > 1.01)
        return cancel();
      // The controls of a video are at its foot.
      const el = e.target as HTMLElement;
      if (el.tagName === "VIDEO" && one.clientY > el.getBoundingClientRect().bottom - 72) return;
      from.current = { x: one.clientX, y: one.clientY, at: e.timeStamp };
    },
    onTouchMove: (e: TouchEvent) => {
      const one = e.touches[0];
      const start = from.current;
      if (!start || !one) return;
      const [x, y] = [one.clientX - start.x, one.clientY - start.y];
      // The first few pixels say which way it goes, for good.
      if (!start.way && Math.max(Math.abs(x), Math.abs(y)) > 8)
        start.way = Math.abs(x) > Math.abs(y) ? "aside" : "down";
      if (start.way === "down") put(0, Math.max(0, y));
      // It resists where there is no other photo.
      if (start.way === "aside") put(has(x < 0 ? 1 : -1) ? x : x / 4, 0);
    },
    onTouchEnd: (e: TouchEvent) => {
      const one = e.changedTouches[0];
      const start = from.current;
      if (!start?.way || !one) return cancel();
      const by = start.way === "down" ? one.clientY - start.y : one.clientX - start.x;
      const quick = Math.abs(by) > 30 && Math.abs(by) / Math.max(1, e.timeStamp - start.at) > 0.5;
      if (start.way === "down" && by > 0 && (by > CLOSE_AT || quick)) {
        from.current = null;
        return onClose();
      }
      const d = by < 0 ? 1 : -1;
      if (start.way === "aside" && has(d) && (Math.abs(by) > TURN_AT || quick)) return turn(d);
      cancel();
    },
    onTouchCancel: cancel,
  };
}

/** A Live Photo: the still, with its motion played on hover or press (as the member chose), or
 * with the Live button. */
function LivePhoto({
  still,
  hash,
  motion,
  mode,
}: {
  still: Blob;
  hash?: string | null;
  motion?: string;
  mode: PhotoPreferences["live"];
}) {
  const { t } = useTranslation();
  const ref = useRef<HTMLVideoElement>(null);
  const [playing, setPlaying] = useState(false);
  const play = () => {
    const v = ref.current;
    if (!v) return;
    v.currentTime = 0;
    void v.play().catch(() => setPlaying(false));
    setPlaying(true);
  };
  const stop = () => {
    ref.current?.pause();
    setPlaying(false);
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: hover and press preview; the Live button is the accessible path
    <div
      className="absolute inset-0"
      onMouseEnter={mode === "hover" ? play : undefined}
      onMouseLeave={mode === "hover" ? stop : undefined}
      onMouseDown={mode === "press" ? play : undefined}
      onMouseUp={mode === "press" ? stop : undefined}
      onTouchStart={mode !== "never" ? play : undefined}
      onTouchEnd={mode !== "never" ? stop : undefined}
    >
      <PhotoPicture blob={still} hash={hash} className="object-contain" />
      {motion && (
        <video
          ref={ref}
          src={motion}
          muted
          playsInline
          preload="auto"
          onEnded={stop}
          className={cn(
            "pointer-events-none absolute inset-0 size-full object-contain transition-opacity duration-200",
            playing ? "opacity-100" : "opacity-0",
          )}
        />
      )}
      <button
        type="button"
        onClick={() => (playing ? stop() : play())}
        aria-pressed={playing}
        aria-label={t("photos.playLive")}
        disabled={!motion}
        data-compact
        className="absolute top-3 left-3 flex h-(--control-xs) items-center gap-1.5 rounded-full bg-black/50 px-3 text-xs font-medium tracking-wide text-white uppercase backdrop-blur-sm hover:bg-black/70 disabled:opacity-60"
      >
        <Radio className="size-3.5" aria-hidden />
        {t("photos.live")}
      </button>
    </div>
  );
}
