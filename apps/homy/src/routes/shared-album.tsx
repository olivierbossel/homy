import {
  ApiError,
  formatDuration,
  isPhotoFile,
  loadedPhotos,
  PHOTO_ACCEPT,
  type SharedAlbum,
  type SharedInfo,
  type SharedPhoto,
  sectionsOf,
  sharedUrl,
  useSendToAlbum,
  useShareBase,
  useSharedAlbum,
} from "@homy/core";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  ChevronRight,
  Download,
  Expand,
  FileArchive,
  Images,
  Loader2,
  Play,
  Radio,
  Upload,
  X,
} from "lucide-react";
import { useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Timeline } from "@/apps/photos/timeline";
import { OverPhoto, PhotoStage, usePager, Waiting } from "@/apps/photos/viewer-parts";
import { ItemMenu } from "@/components/item-menu";
import { PhotoPicture } from "@/components/photo-picture";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";

/** How to reach the photos of a link. */
interface Link {
  token: string;
  grant: string | null;
  base: string;
}

const photoUrl = (l: Link, id: string, what: "thumbnail" | "file" | "video", download = false) =>
  sharedUrl(l.base, l.token, `photos/${id}/${what}`, { grant: l.grant, download });

const saveFile = (href: string) =>
  Object.assign(document.createElement("a"), { href, download: "" }).click();

/** An album opened through a link: its sub-albums, its photos by month, and what the link allows. */
export function SharedAlbumView({
  token,
  grant,
  info,
}: {
  token: string;
  grant: string | null;
  info: SharedInfo;
}) {
  const { t, i18n } = useTranslation();
  const base = useShareBase();
  const link = useMemo(() => ({ token, grant, base }), [token, grant, base]);
  // In the address: the browser's Back leaves a sub-album, not the link.
  const { album: at } = useSearch({ strict: false }) as { album?: string };
  const navigate = useNavigate();
  const go = (id: string, top: boolean) => {
    window.scrollTo({ top: 0, behavior: "instant" });
    void navigate({ to: "/s/$token", params: { token }, search: { album: top ? undefined : id } });
  };
  const query = useSharedAlbum(token, at, grant);
  const album = query.data;
  const photos = useMemo(
    () => loadedPhotos(album?.photos ?? [], sectionsOf(album?.photos ?? [], "month")),
    [album],
  );
  const [open, setOpen] = useState<number | null>(null);
  const [adding, setAdding] = useState(false);

  if (query.isPending)
    return (
      <div className="grid grid-cols-3 gap-1.5 sm:grid-cols-4 lg:grid-cols-6">
        {Array.from({ length: 12 }, (_, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: static placeholders
          <Skeleton key={i} className="aspect-square rounded-xl" />
        ))}
      </div>
    );
  if (!album)
    return (
      <p className="panel px-6 py-14 text-center text-muted-foreground" role="alert">
        {query.error instanceof ApiError ? t("share.gone") : t("errors.offline")}
      </p>
    );

  const top = album.trail[0]?.id;
  const count = [
    album.photos.length > 0 && t("photos.count", { count: album.photos.length }),
    album.albums.length > 0 && t("photos.albumCount", { count: album.albums.length }),
  ].filter(Boolean);
  return (
    <section aria-label={album.name} className="grid gap-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div className="min-w-0">
          {album.trail.length > 1 && (
            <nav
              aria-label={t("share.albumPath")}
              className="mb-1 flex flex-wrap items-center gap-1 text-sm text-muted-foreground"
            >
              {album.trail.slice(0, -1).map((a, i) => (
                <span key={a.id} className="flex items-center gap-1">
                  {i > 0 && <ChevronRight className="size-3.5" aria-hidden />}
                  <button
                    type="button"
                    className="min-h-(--control-sm) rounded-md px-1.5 hover:text-foreground"
                    onClick={() => go(a.id, a.id === top)}
                  >
                    {a.name}
                  </button>
                </span>
              ))}
            </nav>
          )}
          <h1 className="text-3xl font-light tracking-tight break-words">{album.name}</h1>
          {count.length > 0 && (
            <p className="mt-1 text-sm text-muted-foreground tabular-nums">{count.join(" · ")}</p>
          )}
        </div>
        <div className="flex flex-wrap gap-2 max-sm:w-full max-sm:*:flex-1">
          {info.allow_download && count.length > 0 && (
            <Button asChild variant="outline">
              <a href={sharedUrl(base, token, "zip", { album: at, grant })}>
                <FileArchive />
                {t("share.downloadZip")}
              </a>
            </Button>
          )}
          {info.allow_uploads && (
            <Button onClick={() => setAdding(true)}>
              <Upload />
              {t("share.addPhotos")}
            </Button>
          )}
        </div>
      </div>

      {album.albums.length > 0 && (
        <ul
          aria-label={t("photos.subAlbums")}
          className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5"
        >
          {album.albums.map((a) => (
            <li key={a.id}>
              <SubAlbum album={a} link={link} onOpen={() => go(a.id, false)} />
            </li>
          ))}
        </ul>
      )}

      {photos.total > 0 ? (
        <Timeline key={album.id} photos={photos} label={album.name}>
          {(p, i) => (
            <ItemMenu
              key={p.id}
              actions={[
                { label: t("itemMenu.open"), icon: Expand, onSelect: () => setOpen(i) },
                info.allow_download && {
                  label: t("share.download"),
                  icon: Download,
                  onSelect: () => saveFile(photoUrl(link, p.id, "file", true)),
                },
              ]}
            >
              <li data-index={i}>
                <Thumb
                  photo={p}
                  src={photoUrl(link, p.id, "thumbnail")}
                  locale={i18n.language}
                  onOpen={() => setOpen(i)}
                />
              </li>
            </ItemMenu>
          )}
        </Timeline>
      ) : (
        album.albums.length === 0 && (
          <div className="panel flex flex-col items-center gap-3 px-6 py-16 text-center text-muted-foreground">
            <Images className="size-7" strokeWidth={1.5} aria-hidden />
            <p>{t("share.photosEmpty")}</p>
          </div>
        )
      )}

      <Viewer
        photos={album.photos}
        index={open}
        link={link}
        download={info.allow_download}
        onIndex={setOpen}
        onClose={() => setOpen(null)}
      />
      {info.allow_uploads && (
        <AddPhotos link={link} name={info.name} open={adding} onOpenChange={setAdding} />
      )}
    </section>
  );
}

const dateOf = (p: SharedPhoto, locale: string) =>
  new Date(p.taken_at).toLocaleDateString(locale, {
    day: "numeric",
    month: "long",
    year: "numeric",
  });

function Thumb({
  photo,
  src,
  locale,
  onOpen,
}: {
  photo: SharedPhoto;
  src: string;
  locale: string;
  onOpen: () => void;
}) {
  const { t } = useTranslation();
  const label = [
    t("photos.taken", { date: dateOf(photo, locale) }),
    photo.kind === "video" &&
      t("photos.videoLength", { duration: formatDuration(photo.duration_ms ?? 0) }),
    photo.kind === "live" && t("photos.livePhoto"),
  ]
    .filter(Boolean)
    .join(", ");
  return (
    <button
      type="button"
      onClick={onOpen}
      aria-label={label}
      data-arrow-item
      className="group relative block aspect-square w-full overflow-hidden rounded-xl bg-secondary"
    >
      <PhotoPicture
        src={src}
        hash={photo.thumbhash}
        className="transition duration-300 group-hover:scale-[1.03]"
      />
      {photo.kind === "video" && (
        <span className="absolute right-1.5 bottom-1.5 flex items-center gap-1 rounded-full bg-black/55 py-0.5 pr-2 pl-1.5 text-[11px] font-medium text-white tabular-nums">
          <Play className="size-3 fill-current" aria-hidden />
          {photo.duration_ms != null && formatDuration(photo.duration_ms)}
        </span>
      )}
      {photo.kind === "live" && (
        <span className="absolute right-1.5 bottom-1.5 grid size-6 place-items-center rounded-full bg-black/45 text-white">
          <Radio className="size-3.5" aria-hidden />
        </span>
      )}
    </button>
  );
}

function SubAlbum({
  album,
  link,
  onOpen,
}: {
  album: SharedAlbum["albums"][number];
  link: Link;
  onOpen: () => void;
}) {
  const { t } = useTranslation();
  const parts = [
    album.photo_count > 0 && t("photos.count", { count: album.photo_count }),
    album.album_count > 0 && t("photos.albumCount", { count: album.album_count }),
  ].filter(Boolean);
  return (
    <button
      type="button"
      onClick={onOpen}
      className="group grid w-full gap-2 rounded-2xl text-left"
    >
      <span className="relative grid aspect-[4/3] place-items-center overflow-hidden rounded-xl bg-secondary">
        {album.cover_id ? (
          <PhotoPicture
            src={photoUrl(link, album.cover_id, "thumbnail")}
            hash={album.cover_thumbhash}
            className="transition duration-300 group-hover:scale-[1.03]"
          />
        ) : (
          <Images className="size-6 text-muted-foreground" strokeWidth={1.5} aria-hidden />
        )}
      </span>
      <span className="min-w-0 px-1">
        <span className="block truncate font-medium">{album.name}</span>
        <span className="block text-xs text-muted-foreground tabular-nums">
          {parts.join(" · ") || t("photos.emptyAlbum")}
        </span>
      </span>
    </button>
  );
}

/** The open photo, as members see it but with nothing about it than its date. */
function Viewer({
  photos,
  index,
  link,
  download,
  onIndex,
  onClose,
}: {
  photos: SharedPhoto[];
  index: number | null;
  link: Link;
  download: boolean;
  onIndex: (i: number) => void;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const current = index == null ? undefined : photos[index];
  // The photo stays in its place while the viewer fades out.
  const [last, setLast] = useState(current);
  if (current && current !== last) setLast(current);
  const at = useRef(index);
  if (index != null) at.current = index;
  const photo = current ?? last;
  const pager = usePager(index, photos.length, onIndex);
  return (
    <Dialog open={!!current} onOpenChange={(o) => !o && onClose()}>
      <DialogContent
        showCloseButton={false}
        overlayClassName="bg-black/60"
        size="full"
        className="flex"
        onOpenAutoFocus={(e) => {
          e.preventDefault();
          (e.currentTarget as HTMLElement).focus();
        }}
        onCloseAutoFocus={(e) => {
          e.preventDefault();
          document
            .querySelector<HTMLElement>(`li[data-index="${at.current}"] [data-arrow-item]`)
            ?.focus();
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowLeft") pager.go(-1);
          if (e.key === "ArrowRight") pager.go(1);
        }}
      >
        <DialogTitle className="sr-only">
          {photo && t("photos.taken", { date: dateOf(photo, i18n.language) })}
        </DialogTitle>
        <DialogDescription className="sr-only">{t("share.sharedWithYou")}</DialogDescription>
        <PhotoStage
          photo={photo}
          index={index}
          total={photos.length}
          pager={pager}
          onClose={onClose}
          render={(p, leaving, onMeasure) =>
            p && <Shown photo={p} link={link} leaving={leaving} onMeasure={onMeasure} />
          }
        >
          {photo && (
            <div className="absolute top-3 right-3 flex gap-1.5">
              {download && (
                <OverPhoto
                  icon={Download}
                  label={t("share.download")}
                  onClick={() => saveFile(photoUrl(link, photo.id, "file", true))}
                />
              )}
              <OverPhoto icon={X} label={t("photos.close")} onClick={onClose} />
            </div>
          )}
        </PhotoStage>
      </DialogContent>
    </Dialog>
  );
}

function Shown({
  photo,
  link,
  leaving,
  onMeasure,
}: {
  photo: SharedPhoto;
  link: Link;
  leaving: boolean;
  onMeasure: (ratio: number) => void;
}) {
  const { t } = useTranslation();
  const [failed, setFailed] = useState(false);
  const thumbnail = photoUrl(link, photo.id, "thumbnail");
  if (failed)
    return (
      <p className="grid size-full place-items-center bg-neutral-900 p-6 text-center text-sm text-white/80">
        {t(photo.kind === "video" ? "photos.cantPlay" : "share.cantLoad")}
      </p>
    );
  if (photo.kind === "video")
    return leaving ? (
      <PhotoPicture src={thumbnail} hash={photo.thumbhash} className="object-contain" />
    ) : (
      // biome-ignore lint/a11y/useMediaCaption: a family's own video has no captions
      <video
        src={photoUrl(link, photo.id, "video")}
        poster={thumbnail}
        controls
        autoPlay
        playsInline
        onError={() => setFailed(true)}
        onLoadedMetadata={(e) => {
          const { videoWidth: w, videoHeight: h } = e.currentTarget;
          if (w && h) onMeasure(w / h);
        }}
        className="size-full object-contain"
      />
    );
  return (
    <>
      {!photo.thumbhash && <Waiting />}
      <PhotoPicture
        src={photoUrl(link, photo.id, "file")}
        hash={photo.thumbhash}
        onLoad={(img) => img.naturalHeight && onMeasure(img.naturalWidth / img.naturalHeight)}
        onError={() => setFailed(true)}
        className="object-contain"
      />
    </>
  );
}

/** Send photos and videos to the album: they wait there until a member accepts them. */
function AddPhotos({
  link,
  name,
  open,
  onOpenChange,
}: {
  link: Link;
  name: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { t } = useTranslation();
  const send = useSendToAlbum(link.token, link.grant);
  const input = useRef<HTMLInputElement>(null);
  const [who, setWho] = useState("");
  const [files, setFiles] = useState<File[]>([]);
  const [done, setDone] = useState<number | null>(null);
  const [sent, setSent] = useState(0);
  const [failed, setFailed] = useState<{ file: File; why: string }[]>([]);
  const busy = done !== null;

  const start = async (list: File[]) => {
    setFailed([]);
    setSent(0);
    setDone(0);
    // One after the other: a phone's connection is slow enough, and others may be sending too.
    for (const file of list) {
      try {
        await send(file, who);
        setSent((n) => n + 1);
      } catch (e) {
        const why = errorMessage(e, t);
        setFailed((all) => [...all, { file, why }]);
      }
      setDone((n) => (n ?? 0) + 1);
    }
    setDone(null);
    setFiles([]);
  };
  const over = !busy && (sent > 0 || failed.length > 0);
  const close = () => {
    if (busy) return;
    onOpenChange(false);
    setSent(0);
    setFailed([]);
    setFiles([]);
  };

  return (
    <Dialog open={open} onOpenChange={(o) => !o && close()}>
      <DialogContent size="md" showCloseButton={!busy}>
        <DialogHeader>
          <DialogTitle className="pr-8 leading-tight">
            {t("share.addPhotosTitle", { name })}
          </DialogTitle>
          <DialogDescription>{t("share.addPhotosHint")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          <div role="status" className="grid gap-3 empty:hidden">
            {busy && (
              <p className="flex items-center gap-2 text-sm tabular-nums">
                <Loader2 className="size-4 animate-spin" aria-hidden />
                {t("share.sending", { done, total: files.length })}
              </p>
            )}
            {over && sent > 0 && <p className="text-sm">{t("share.sent", { count: sent })}</p>}
            {over && failed.length > 0 && (
              <div className="grid gap-1 text-sm">
                <p className="text-destructive">{t("share.notSent", { count: failed.length })}</p>
                <ul className="grid gap-1 text-muted-foreground">
                  {failed.map((f, i) => (
                    // biome-ignore lint/suspicious/noArrayIndexKey: files may share a name
                    <li key={i} className="break-words">
                      {f.file.name}: {f.why}
                    </li>
                  ))}
                </ul>
              </div>
            )}
          </div>
          {!busy && !over && (
            <>
              <div className="grid gap-1.5">
                <Label htmlFor="visitor-name">{t("share.yourName")}</Label>
                <Input
                  id="visitor-name"
                  autoComplete="name"
                  maxLength={80}
                  value={who}
                  onChange={(e) => setWho(e.target.value)}
                />
              </div>
              <Button variant="outline" onClick={() => input.current?.click()}>
                <Images />
                {files.length > 0
                  ? files.length === 1
                    ? files[0]?.name
                    : t("photos.selected", { count: files.length })
                  : t("share.choosePhotos")}
              </Button>
            </>
          )}
          <input
            ref={input}
            type="file"
            multiple
            hidden
            accept={PHOTO_ACCEPT}
            aria-label={t("share.choosePhotos")}
            onChange={(e) => {
              setFiles([...(e.target.files ?? [])].filter(isPhotoFile));
              e.target.value = "";
            }}
          />
        </DialogBody>
        <DialogFooter>
          {over ? (
            <>
              {failed.length > 0 && (
                <Button
                  variant="outline"
                  onClick={() => {
                    const again = failed.map((f) => f.file);
                    setFiles(again);
                    void start(again);
                  }}
                >
                  {t("share.retry")}
                </Button>
              )}
              <Button onClick={close}>{t("share.done")}</Button>
            </>
          ) : (
            <Button disabled={busy || files.length === 0} onClick={() => void start(files)}>
              <Upload />
              {files.length ? t("share.send", { count: files.length }) : t("share.sendNone")}
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
