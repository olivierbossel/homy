import {
  ALBUM_PATTERNS,
  type Album,
  albumOptions,
  albumTrail,
  patternNames,
  type Space,
  subAlbums,
  useCreateAlbum,
  useFilePhotos,
  usePhotoImage,
  usePhotoSettings,
  useSpaceWord,
  useUpdateAlbum,
} from "@homy/core";
import { Images } from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useObjectUrl } from "@/components/file-preview";
import { PrivateMark, SpacePicker } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { errorMessage } from "@/lib/errors";

const NONE = "none";

/** The i18n key of each ready-made pattern. */
export const PATTERN_KEYS: Record<string, string> = {
  "%year": "patternYear",
  "%year/%month": "patternMonth",
  "%year/%month_name": "patternMonthName",
  "%year/%month/%day": "patternDay",
};

/** Pick an album by its path, or none. */
export function AlbumSelect({
  id,
  albums,
  value,
  onChange,
  none,
  exclude,
}: {
  id: string;
  albums: Album[];
  value: string | null;
  onChange: (id: string | null) => void;
  none: string;
  exclude?: Set<string>;
}) {
  const options = albumOptions(albums).filter((o) => !exclude?.has(o.album.id));
  return (
    <Select value={value ?? NONE} onValueChange={(v) => onChange(v === NONE ? null : v)}>
      <SelectTrigger id={id} className="w-full">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <SelectItem value={NONE}>{none}</SelectItem>
        {options.map((o) => (
          <SelectItem key={o.album.id} value={o.album.id}>
            {o.path}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

/** An album and every album below it: where it can't move to. */
function withSubAlbums(albums: Album[], id: string): Set<string> {
  const out = new Set([id]);
  const walk = (parent: string) => {
    for (const a of subAlbums(albums, parent)) {
      if (out.has(a.id)) continue;
      out.add(a.id);
      walk(a.id);
    }
  };
  walk(id);
  return out;
}

export type AlbumDialogState =
  { mode: "new"; parentId: string | null } | { mode: "edit"; album: Album } | null;

/** Create an album (in another one, or at the top), or rename and move one. */
export function AlbumDialog({
  state,
  albums,
  defaultSpace,
  onClose,
  onCreated,
}: {
  state: AlbumDialogState;
  albums: Album[];
  defaultSpace: Space;
  onClose: () => void;
  onCreated: (id: string) => void;
}) {
  const { t } = useTranslation();
  const spaceWord = useSpaceWord();
  const ids = useId();
  const create = useCreateAlbum();
  const update = useUpdateAlbum();
  const [name, setName] = useState("");
  const [space, setSpace] = useState<Space>(defaultSpace);
  const [parent, setParent] = useState<string | null>(null);
  useEffect(() => {
    if (!state) return;
    if (state.mode === "edit") {
      setName(state.album.name);
      setSpace(spaceWord(state.album.space_id));
      setParent(state.album.parent_id ?? null);
    } else {
      const p = albums.find((a) => a.id === state.parentId);
      setName("");
      setSpace(p ? spaceWord(p.space_id) : defaultSpace);
      setParent(state.parentId);
    }
  }, [state, albums, defaultSpace, spaceWord]);
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const submit = () => {
    if (!state || !name.trim()) return;
    if (state.mode === "edit") {
      const a = state.album;
      const was: Space = spaceWord(a.space_id);
      update.mutate(
        {
          id: a.id,
          name,
          ...(space !== was && { space }),
          ...(parent !== (a.parent_id ?? null) && { parent_id: parent }),
        },
        { onSuccess: onClose, onError },
      );
    } else
      create.mutate(
        { name, space, parent_id: parent },
        {
          onSuccess: (a) => {
            onCreated(a.id);
            onClose();
          },
          onError,
        },
      );
  };
  return (
    <Dialog open={!!state} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-sm">
        <DialogHeader>
          <DialogTitle>
            {state?.mode === "edit"
              ? t("photos.editAlbum")
              : state?.parentId
                ? t("photos.newSubAlbum")
                : t("photos.newAlbum")}
          </DialogTitle>
          <DialogDescription className="sr-only">{t("photos.albumName")}</DialogDescription>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-name`}>{t("photos.albumName")}</Label>
            <Input
              id={`${ids}-name`}
              value={name}
              autoFocus
              onChange={(e) => setName(e.target.value)}
              className="h-11 rounded-xl"
            />
          </div>
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-parent`}>{t("photos.inAlbum")}</Label>
            <AlbumSelect
              id={`${ids}-parent`}
              albums={albums}
              value={parent}
              onChange={setParent}
              none={t("photos.topLevel")}
              exclude={state?.mode === "edit" ? withSubAlbums(albums, state.album.id) : undefined}
            />
          </div>
          <SpacePicker value={space} onChange={setSpace} />
          <DialogFooter>
            <Button type="button" variant="ghost" className="rounded-full" onClick={onClose}>
              {t("photos.cancel")}
            </Button>
            <Button
              type="submit"
              className="rounded-full px-6"
              disabled={create.isPending || update.isPending || !name.trim()}
            >
              {state?.mode === "edit" ? t("photos.save") : t("photos.create")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

/** Move photos into an album (their folder on storages), sorted into sub-albums by date. */
export function FileDialog({
  photoIds,
  albums,
  initialAlbum,
  onClose,
  onDone,
}: {
  /** `null` while closed. */
  photoIds: string[] | null;
  albums: Album[];
  initialAlbum: string | null;
  onClose: () => void;
  onDone: () => void;
}) {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const file = useFilePhotos();
  const [album, setAlbum] = useState<string | null>(null);
  const [pattern, setPattern] = useState(NONE);
  const open = !!photoIds;
  const nesting = usePhotoSettings().data?.album_nesting ?? null;
  useEffect(() => {
    if (!open) return;
    setAlbum(initialAlbum);
    setPattern(nesting && nesting in PATTERN_KEYS ? nesting : NONE);
  }, [open, initialAlbum, nesting]);
  const sorted = album && pattern !== NONE ? pattern : null;
  const example = album
    ? [
        ...albumTrail(albums, album).map((a) => a.name),
        ...(sorted ? patternNames(sorted, new Date(), i18n.language) : []),
      ].join(" › ")
    : t("photos.timeline");
  const submit = () => {
    if (!photoIds) return;
    file.mutate(
      { photo_ids: photoIds, album_id: album, pattern: sorted },
      {
        onSuccess: (r) => {
          toast.success(t("photos.moved", { count: r.filed }));
          onDone();
          onClose();
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  };
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-sm">
        <DialogHeader>
          <DialogTitle>{t("photos.moveTitle", { count: photoIds?.length ?? 0 })}</DialogTitle>
          <DialogDescription>{t("photos.moveHint")}</DialogDescription>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-album`}>{t("photos.album")}</Label>
            <AlbumSelect
              id={`${ids}-album`}
              albums={albums}
              value={album}
              onChange={setAlbum}
              none={t("photos.noAlbum")}
            />
          </div>
          {album && (
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-pattern`}>{t("photos.sortByDate")}</Label>
              <Select value={pattern} onValueChange={setPattern}>
                <SelectTrigger id={`${ids}-pattern`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value={NONE}>{t("photos.patternNone")}</SelectItem>
                  {ALBUM_PATTERNS.map((p) => (
                    <SelectItem key={p} value={p}>
                      {t(`photos.${PATTERN_KEYS[p] ?? "patternYear"}`)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          )}
          <p className="text-sm text-muted-foreground">{t("photos.example", { path: example })}</p>
          <DialogFooter>
            <Button type="button" variant="ghost" className="rounded-full" onClick={onClose}>
              {t("photos.cancel")}
            </Button>
            <Button type="submit" className="rounded-full px-6" disabled={file.isPending}>
              {t("photos.move")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

/** A sub-album: its cover, name and what it holds. */
export function AlbumTile({ album, onOpen }: { album: Album; onOpen: () => void }) {
  const { t } = useTranslation();
  const img = usePhotoImage(album.cover_id ?? null, true);
  const url = useObjectUrl(img.data);
  const parts = [
    album.photo_count > 0 && t("photos.count", { count: album.photo_count }),
    album.album_count > 0 && t("photos.albumCount", { count: album.album_count }),
  ].filter(Boolean);
  return (
    <button
      type="button"
      onClick={onOpen}
      className="group grid gap-2 rounded-2xl text-left outline-none focus-visible:ring-2 focus-visible:ring-ring"
    >
      <span className="grid aspect-[4/3] place-items-center overflow-hidden rounded-xl bg-secondary">
        {url ? (
          <img
            src={url}
            alt=""
            className="size-full object-cover transition duration-300 group-hover:scale-[1.03]"
            draggable={false}
          />
        ) : (
          <Images className="size-6 text-muted-foreground" strokeWidth={1.5} aria-hidden />
        )}
      </span>
      <span className="min-w-0 px-1">
        <span className="flex items-center gap-1.5 truncate font-medium">
          {album.name}
          <PrivateMark spaceId={album.space_id} />
        </span>
        <span className="block text-xs text-muted-foreground tabular-nums">
          {parts.join(" · ") || t("photos.emptyAlbum")}
        </span>
      </span>
    </button>
  );
}
