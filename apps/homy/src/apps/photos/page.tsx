import {
  type Album,
  albumOptions,
  albumTrail,
  downloadName,
  editablePhoto,
  eventSearch,
  formatDuration,
  isPhotoFile,
  isSearch,
  loadedPhotos,
  moveRange,
  type Person,
  PHOTO_ACCEPT,
  type Photo,
  type PhotoEvent,
  type PhotoList,
  type PhotoSearch,
  pairLivePhotos,
  photoSection,
  photoVersion,
  type Space,
  sectionLabel,
  subAlbums,
  type TimelinePlace,
  useAddToAlbum,
  useAiSettings,
  useAlbumFromSearch,
  useAlbums,
  useAttachMotion,
  useBlurryPhotos,
  useCanEditPhoto,
  useCanManagePeople,
  useCreateAlbum,
  useCurrentHousehold,
  useDefaultSpace,
  useDeleteAlbum,
  useDeletePhoto,
  useDocumentSuggestions,
  useDownloadPhoto,
  useFilePhotos,
  useIsMarked,
  useMovePhoto,
  useOwnership,
  usePeople,
  usePhotoImage,
  usePhotoPreferences,
  usePhotoSearch,
  usePhotoSettings,
  usePhotoSupport,
  usePhotoTimeline,
  useSpaceOf,
  useUploadPhoto,
} from "@homy/core";
import { cn } from "cn";
import {
  CalendarSearch,
  Check,
  ChevronRight,
  Clock,
  Download,
  Expand,
  Film,
  FolderInput,
  FolderPlus,
  History,
  Images,
  ListChecks,
  Lock,
  Pencil,
  PencilLine,
  Play,
  Radio,
  Search,
  Settings2,
  Shrink,
  Trash2,
  Upload,
  UserPlus,
  Users,
  X,
} from "lucide-react";
import {
  type KeyboardEvent,
  type MouseEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useAddFiles, useSpaceInside } from "@/components/add-files-dialog";
import { openEditor, showVersions } from "@/components/editor/store";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { PageHeader, PlaceButton } from "@/components/page-bar";
import { PhotoPicture } from "@/components/photo-picture";
import { SpaceIcon } from "@/components/space-look";
import { useAudience, useShareAction, useSpaceLabel, useSpaceName } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { errorMessage } from "@/lib/errors";
import { useMedia } from "@/lib/media";
import { tileStyle } from "@/lib/modules";
import { useLeaving } from "@/lib/motion";
import { useOpenParam } from "@/lib/open-param";
import { pickKeys, pickMode, useEscapeSelecting } from "@/lib/selecting";
import { useUserSettings } from "@/lib/user-settings";
import { useAlbumAddress } from "./album-address";
import { AlbumPicker } from "./album-picker";
import { AlbumDialog, type AlbumDialogState, AlbumTile, FileDialog } from "./albums";
import { CompressDialog } from "./compression";
import {
  AddPersonDialog,
  AnalysisNote,
  BlurryView,
  DocumentsView,
  DuplicatesView,
  EventsView,
  eventLabel,
  PeopleView,
  PersonActions,
  PlacesView,
  personName,
} from "./insights";
import { Slideshow } from "./slideshow";
import { DateDialog, Timeline, type TimelineHandle, useGrid } from "./timeline";
import { PhotoViewer } from "./viewer";
import { VisitorPhotosPanel } from "./visitor-photos";

const VIEWS = [
  "photos",
  "people",
  "places",
  "events",
  "duplicates",
  "blurry",
  "documents",
] as const;
type View = (typeof VIEWS)[number];
const VIEW_KEYS: Record<View, string> = {
  photos: "photos.viewPhotos",
  people: "photos.viewPeople",
  places: "photos.viewPlaces",
  events: "photos.viewEvents",
  duplicates: "photos.viewDuplicates",
  blurry: "photos.viewBlurry",
  documents: "photos.viewDocuments",
};

/** `value`, once it has stopped changing for `ms`. */
function useDebounced<T>(value: T, ms: number): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const id = setTimeout(() => setV(value), ms);
    return () => clearTimeout(id);
  }, [value, ms]);
  return v;
}

export function PhotosPage() {
  const userSettings = useUserSettings();
  const phone = !useMedia("(min-width: 48rem)");
  const { t, i18n } = useTranslation();
  const { albumId, setAlbumId, address } = useAlbumAddress(() => {
    clearFilters();
    setView("photos");
  });
  const [openIndex, setOpenIndex] = useState<number | null>(null);
  const [selecting, setSelecting] = useState(false);
  // `ranged`: what the last range brought, which goes when its end moves.
  const [{ selected }, setSelection] = useState<{ selected: Set<string>; ranged: string[] }>(
    () => ({ selected: new Set(), ranged: [] }),
  );
  const [albumDialog, setAlbumDialog] = useState<AlbumDialogState>(null);
  const [filing, setFiling] = useState<string[] | null>(null);
  const [naming, setNaming] = useState<string | null>(null);
  // The photos a delete waits to be confirmed for: the selection, or one from its menu.
  const [deleting, setDeleting] = useState<string[] | null>(null);
  const [compressing, setCompressing] = useState<{ id: string; name: string } | null>(null);
  const [view, setView] = useState<View>("photos");
  const [text, setText] = useState("");
  const q = useDebounced(text.trim(), 300);
  const [person, setPerson] = useState<Person | null>(null);
  const [place, setPlace] = useState<string | null>(null);
  const [event, setEvent] = useState<PhotoEvent | null>(null);
  const defaultSpace = useDefaultSpace();
  const preferences = usePhotoPreferences();
  const mine = preferences.data;
  const prefs = mine?.preferences;
  const spaceLabel = useSpaceLabel();
  // Where new photos and albums start: the member's choice for photos.
  const target: Space = mine?.upload_space ?? defaultSpace;
  const [slideshow, setSlideshow] = useState(false);
  const grouping = prefs?.grouping ?? "month";
  const timeline = usePhotoTimeline(
    {
      album_id: albumId,
      oldest_first: prefs?.oldest_first || undefined,
      hide_documents: prefs?.hide_documents || undefined,
    },
    grouping,
  );
  const timelineRef = useRef<TimelineHandle>(null);
  // The section at the top of the window, for the bar.
  const [placeKey, setPlaceKey] = useState("");
  const [pickingDate, setPickingDate] = useState(false);
  const query = {
    q: q || undefined,
    person_id: person?.id,
    place: place ?? undefined,
    ...(event ? eventSearch(event) : {}),
    album_id: albumId,
  };
  const searching = isSearch({ ...query, album_id: undefined });
  const search = usePhotoSearch(searching ? query : null);
  const results = search.data?.items;
  // Words rank by relevance; filters alone keep the timeline's sections.
  const found = useMemo(() => {
    const list = results ?? [];
    if (q) return loadedPhotos(list, [{ key: "", count: list.length }]);
    const counts = new Map<string, number>();
    for (const p of list) {
      const k = photoSection(p, grouping);
      counts.set(k, (counts.get(k) ?? 0) + 1);
    }
    return loadedPhotos(
      list,
      [...counts].map(([key, count]) => ({ key, count })),
    );
  }, [results, q, grouping]);
  const shown: PhotoList = searching ? found : timeline;
  const loading = searching ? search.isLoading : !timeline.ready;
  const people = usePeople(true).data ?? [];
  const createAlbum = useCreateAlbum();
  const albumFrom = useAlbumFromSearch();
  const albumList = useAlbums();
  const albums = albumList.data ?? [];
  const upload = useUploadPhoto();
  const attachMotion = useAttachMotion();
  const support = usePhotoSupport().data;
  const addToAlbum = useAddToAlbum();
  const filePhotos = useFilePhotos();
  const del = useDeletePhoto();
  const delAlbum = useDeleteAlbum();
  const move = useMovePhoto();
  const ownership = useOwnership();
  const role = useCurrentHousehold()?.role;
  const manager = role === "owner" || role === "admin";
  const fetchFile = useDownloadPhoto();
  const downloadPhoto = async (p: Photo) => {
    try {
      const compatible = prefs?.download === "compatible";
      const blob = await fetchFile(p.id, compatible);
      const href = URL.createObjectURL(blob);
      const name = compatible ? downloadName(p.filename, blob.type) : p.filename;
      Object.assign(document.createElement("a"), { href, download: name }).click();
      setTimeout(() => URL.revokeObjectURL(href), 1000);
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };
  // A link asks for a person, by id: shown once people are known.
  const [linkedPerson, setLinkedPerson] = useState<string | null>(null);
  // A link asks for a photo: open it in the lightbox once the timeline has it.
  const linked = useOpenParam(
    "/photos",
    "photos",
    {
      upload: () => adding.open(),
      "new-album": () => setAlbumDialog({ mode: "new", parentId: null }),
    },
    {
      q: (words) => searchFor(words),
      person: setLinkedPerson,
    },
    address,
  );
  const linkedPersonOf = people.find((p) => p.id === linkedPerson);
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each link, when people are known
  useEffect(() => {
    if (!linkedPersonOf) return;
    open({ person: linkedPersonOf });
    setLinkedPerson(null);
  }, [linkedPersonOf]);
  const photoSettings = usePhotoSettings().data;
  const canManagePeople = useCanManagePeople();
  const canNamePeople = canManagePeople && !!photoSettings?.analysis && photoSettings.people;
  const papers = useDocumentSuggestions().data ?? [];
  const blurry = useBlurryPhotos().data ?? [];
  const searchSource = useAiSettings().data?.capabilities.find(
    (c) => c.capability === "photo_vision",
  )?.source;
  // The linked photo, when the timeline leaves it out: shown on its own.
  const [alone, setAlone] = useState<Photo | null>(null);
  const linkDone = useRef<string | null>(null);
  const { ready, find } = timeline;
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each link, when the dates are known
  useEffect(() => {
    if (!linked || !ready || linkDone.current === linked.id) return;
    linkDone.current = linked.id;
    find(linked.id)
      .then(({ photo, index }) => {
        if (index == null) setAlone(photo);
        else setOpenIndex(index);
      })
      .catch((e) => toast.error(errorMessage(e, t)));
  }, [linked, ready]);
  // The photos around the open one.
  const { ensure } = shown;
  useEffect(() => {
    if (openIndex != null) ensure(openIndex - 3, openIndex + 3, "viewer");
  }, [openIndex, ensure]);
  const album = albums.find((a) => a.id === albumId);
  // An old address, or an album just deleted: all photos.
  const seenAlbum = useRef<string | undefined>(undefined);
  if (album) seenAlbum.current = album.id;
  const albumGone = !!albumId && !album && albumList.isSuccess && !albumList.isFetching;
  const left = useRef<string | undefined>(undefined);
  if (album) left.current = undefined;
  useEffect(() => {
    // Once: the address takes a moment to change.
    if (!albumGone || left.current === albumId) return;
    left.current = albumId;
    if (seenAlbum.current !== albumId) toast.info(t("photos.albumGone"));
    setAlbumId(undefined, { replace: true });
  }, [albumGone, albumId, setAlbumId, t]);
  // Added in an album (or my default album): filed there.
  const into = album ?? albums.find((a) => a.id === prefs?.default_album);
  const trail = albumTrail(albums, albumId);
  const children = albumId ? subAlbums(albums, albumId) : [];

  const grid = useGrid(prefs?.grid);

  // Where a range starts: the last photo picked.
  // `ends` counts the ranges from there: only the last one asked for counts.
  const anchor = useRef<(TimelinePlace & { ends: number }) | null>(null);
  // Another object once cleared, for a range that is still being read.
  const round = useRef({});
  const clearSelection = useCallback(() => {
    anchor.current = null;
    round.current = {};
    setSelection({ selected: new Set(), ranged: [] });
  }, []);
  // Leaving selection mode, or changing what is shown, clears the selection.
  // biome-ignore lint/correctness/useExhaustiveDependencies: reset on filter changes
  useEffect(clearSelection, [clearSelection, albumId, q, person, place, event]);
  useEffect(() => {
    if (!selecting) clearSelection();
  }, [selecting, clearSelection]);
  useEscapeSelecting(selecting, () => setSelecting(false));
  const picked = useLeaving(selecting && selected.size > 0 ? selected : null);

  const searchField = useRef<HTMLInputElement>(null);
  const searchFor = (words: string) => {
    setText(words);
    if (words.trim()) setView("photos");
  };
  const clearFilters = () => {
    setText("");
    setPerson(null);
    setPlace(null);
    setEvent(null);
  };
  const open = (f: { person?: Person; place?: string; event?: PhotoEvent }) => {
    clearFilters();
    setAlbumId(undefined);
    setPerson(f.person ?? null);
    setPlace(f.place ?? null);
    setEvent(f.event ?? null);
    setView("photos");
  };
  const filters = [
    person && { key: "person", label: personName(t, person), clear: () => setPerson(null) },
    place && { key: "place", label: place, clear: () => setPlace(null) },
    event && { key: "event", label: eventLabel(event, i18n.language), clear: () => setEvent(null) },
  ].filter(Boolean) as { key: string; label: string; clear: () => void }[];
  const title = person
    ? personName(t, person)
    : event
      ? eventLabel(event, i18n.language)
      : place
        ? place
        : q
          ? t("photos.search")
          : t("nav.photos");

  const makeAlbum = () => {
    if (!event) return;
    const name = eventLabel(event, i18n.language);
    createAlbum.mutate(
      { name, space: target },
      {
        onSuccess: (a) =>
          addToAlbum.mutate(
            { id: a.id, photo_ids: (results ?? []).map((p) => p.id) },
            {
              onSuccess: () => {
                toast.success(t("photos.albumMade", { name }));
                clearFilters();
                setAlbumId(a.id);
              },
              onError: (e) => toast.error(errorMessage(e, t)),
            },
          ),
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  };

  /** An album of an event's or a place's photos, straight from its card. */
  const albumOf = (name: string, search: PhotoSearch) =>
    albumFrom.mutate(
      { name, space: target, search },
      {
        onSuccess: (a) => {
          toast.success(t("photos.albumMade", { name }));
          clearFilters();
          setAlbumId(a.id);
          setView("photos");
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );

  const uploadFiles = async (media: File[], space: Space) => {
    // A Live Photo's still and motion come as two files with the same name.
    const items = pairLivePhotos(media);
    const toastId = toast.loading(t("photos.uploading", { count: items.length }));
    const added: string[] = [];
    for (const { file, motion } of items) {
      try {
        const p = await upload.mutateAsync({ file, filename: file.name, space });
        added.push(p.id);
        if (motion)
          await attachMotion.mutateAsync({ id: p.id, file: motion, filename: motion.name });
      } catch (err) {
        toast.error(`${file.name}: ${errorMessage(err, t)}`);
      }
    }
    // Added in an album (or my default album): filed there, so they get its folder on storages.
    if (into && added.length) await filePhotos.mutateAsync({ photo_ids: added, album_id: into.id });
    if (added.length)
      toast.success(t("photos.uploaded", { count: added.length }), {
        id: toastId,
        description: t("spaces.addedTo", { name: spaceLabel(space) }),
      });
    else toast.dismiss(toastId);
  };

  // Inside a shared album, what is added starts in its space.
  const inside = useSpaceInside(album?.space_id);
  const adding = useAddFiles({
    title: t("photos.upload"),
    dropLabel: t("photos.dropHere"),
    confirmLabel: (list) => t("photos.confirmUpload", { count: pairLivePhotos(list).length }),
    // Nothing is sent before the member's own choice is known.
    space: inside ?? (preferences.isPending ? undefined : target),
    accept: PHOTO_ACCEPT,
    accepts: isPhotoFile,
    onRejected: () => toast.error(t("photos.onlyImages")),
    into: into?.name,
    onAdd: (list, space) => void uploadFiles(list, space),
  });

  const pick = async (id: string, index: number, how: "toggle" | "extend") => {
    const from = anchor.current;
    if (how === "toggle" || !from || !selected.size) {
      setSelecting(true);
      anchor.current = { id, index, ends: 0 };
      setSelection((s) => {
        const next = new Set(s.selected);
        if (how === "extend" || !next.delete(id)) next.add(id);
        return { selected: next, ranged: [] };
      });
      return;
    }
    const mine = round.current;
    const end = ++from.ends;
    const current = () => round.current === mine && from.ends === end;
    try {
      const ids = await shown.idsBetween(from, { id, index });
      if (!current()) return;
      // Another photo was picked meanwhile: the range stays, and the next one starts there.
      const ended = anchor.current !== from;
      setSelection((s) => {
        const next = moveRange(s.selected, ended ? [] : s.ranged, ids);
        return { selected: new Set(next.selected), ranged: ended ? [] : next.ranged };
      });
    } catch (e) {
      if (current()) toast.error(errorMessage(e, t));
    }
  };

  // The viewer's button, which has the focus again when the member keeps the photo.
  const deleteButton = useRef<Element | null>(null);
  const deleteConfirmed = async () => {
    for (const id of deleting ?? []) {
      try {
        await del.mutateAsync(id);
        // Deleted from the viewer: nothing left to show there.
        setOpenIndex(null);
        setAlone(null);
      } catch (err) {
        toast.error(errorMessage(err, t));
      }
    }
    setDeleting(null);
    setSelecting(false);
  };

  // What a photo's context menu (right click, long press) offers.
  const share = useShareAction();
  const canEditPhoto = useCanEditPhoto();
  const photoActions = (p: Photo, i: number): ItemActions => {
    const family = ownership(p.space_id) === "family";
    return [
      { label: t("itemMenu.open"), icon: Expand, onSelect: () => setOpenIndex(i) },
      {
        label: t("photos.download"),
        icon: Download,
        onSelect: () => void downloadPhoto(p),
      },
      canEditPhoto(p) && {
        label: t("editor.edit"),
        icon: PencilLine,
        onSelect: () => openEditor(editablePhoto(p)),
      },
      canEditPhoto(p) && {
        label: t("editor.versions"),
        icon: History,
        onSelect: () => showVersions(editablePhoto(p)),
      },
      !p.awaiting_approval &&
        share.action({ kind: "photo", id: p.id, name: p.filename, spaceId: p.space_id }),
      !p.awaiting_approval && {
        label: family ? t("spaces.moveToMine") : t("spaces.moveToFamily"),
        icon: family ? Lock : Users,
        share: true,
        onSelect: () =>
          move.mutate(
            { id: p.id, space: family ? "mine" : "family" },
            {
              onSuccess: (r) =>
                toast.success(r.awaiting_approval ? t("spaces.askedToShare") : t("spaces.moved")),
              onError: (e) => toast.error(errorMessage(e, t)),
            },
          ),
      },
      share.space({ kind: "photo", id: p.id, name: p.filename, spaceId: p.space_id }),
      albums.length > 0 && {
        label: t("photos.addToAlbum"),
        icon: FolderPlus,
        items: albumOptions(albums).map(({ album: a, path }) => ({
          label: path,
          onSelect: () =>
            addToAlbum.mutate(
              { id: a.id, photo_ids: [p.id] },
              {
                onSuccess: () => toast.success(t("photos.addedToAlbum", { name: a.name })),
                onError: (e) => toast.error(errorMessage(e, t)),
              },
            ),
        })),
      },
      { label: t("photos.moveToAlbum"), icon: FolderInput, onSelect: () => setFiling([p.id]) },
      canNamePeople && {
        label: t("photos.addPerson"),
        icon: UserPlus,
        onSelect: () => setNaming(p.id),
      },
      manager &&
        !p.compressed &&
        p.status === "ready" && {
          label: t("itemMenu.compress"),
          icon: Shrink,
          onSelect: () => setCompressing({ id: p.id, name: p.filename }),
        },
      {
        label: t("photos.delete"),
        icon: Trash2,
        destructive: true,
        separated: true,
        onSelect: () => setDeleting([p.id]),
      },
    ];
  };

  const spaceOf = useSpaceOf();
  const sharedAlbum = (a: Album) => ({
    kind: "album" as const,
    id: a.id,
    name: a.name,
    spaceId: a.space_id,
    link: {
      albumId: a.id,
      name: a.name,
      editable: spaceOf(a.space_id).space?.role === "edit",
    },
  });
  // What an album's context menu offers.
  const albumActions = (a: Album, open?: () => void): ItemActions => [
    open && { label: t("itemMenu.open"), icon: Expand, onSelect: open },
    {
      label: t("photos.editAlbum"),
      icon: Pencil,
      onSelect: () => setAlbumDialog({ mode: "edit", album: a }),
    },
    share.action(sharedAlbum(a)),
    share.space(sharedAlbum(a)),
    {
      label: t("photos.newSubAlbum"),
      icon: FolderPlus,
      onSelect: () => setAlbumDialog({ mode: "new", parentId: a.id }),
    },
    {
      label: t("photos.deleteAlbum"),
      icon: Trash2,
      destructive: true,
      separated: true,
      onSelect: () =>
        delAlbum.mutate(a.id, {
          onSuccess: () => {
            if (albumId === a.id || trail.some((x) => x.id === a.id))
              setAlbumId(a.parent_id ?? undefined, { replace: true });
            toast.success(t("photos.deleteAlbumHint"));
          },
          onError: (e) => toast.error(errorMessage(e, t)),
        }),
    },
  ];

  const filtered = !!albumId;
  // Nothing to choose from before the first album.
  const choosing =
    view === "photos" && !searching && (albumList.isPending || albums.length > 0 || filtered);
  const picker = {
    albums,
    value: albumId,
    onChange: (id: string | undefined) => setAlbumId(id),
    onNew: () => setAlbumDialog({ mode: "new", parentId: null }),
    actions: albumActions,
  };
  const at = placeKey && !q && shown.total > 0 ? sectionLabel(placeKey, i18n.language) : "";

  return (
    <div className="relative grid gap-(--gutter)" {...adding.dropProps}>
      <PageHeader
        title={title}
        above={
          trail.length > 1 && (
            <nav
              aria-label={t("photos.albumPath")}
              className="mb-1 flex flex-wrap items-center gap-1 text-sm text-muted-foreground"
            >
              <button
                type="button"
                className="rounded hover:text-foreground"
                onClick={() => setAlbumId(undefined)}
              >
                {t("photos.timeline")}
              </button>
              {trail.slice(0, -1).map((a) => (
                <span key={a.id} className="flex items-center gap-1">
                  <ChevronRight className="size-3.5" aria-hidden />
                  <button
                    type="button"
                    className="rounded hover:text-foreground"
                    onClick={() => setAlbumId(a.id)}
                  >
                    {a.name}
                  </button>
                </span>
              ))}
            </nav>
          )
        }
        beside={
          choosing && (
            <>
              <AlbumPicker {...picker} />
              {album && (
                <ItemMenuButton
                  actions={albumActions(album)}
                  label={t("itemMenu.actions", { name: album.name })}
                />
              )}
            </>
          )
        }
        subtitle={
          view === "photos" &&
          !loading &&
          (shown.total > 0 || children.length === 0 || searching) && (
            <p className="mt-1 text-sm text-muted-foreground tabular-nums">
              {searching
                ? t("photos.results", { count: shown.total })
                : t("photos.count", { count: shown.total })}
            </p>
          )
        }
        place={
          choosing && phone ? (
            // One button for both: Options goes to a date.
            <AlbumPicker
              bar
              {...picker}
              place={at && sectionLabel(placeKey, i18n.language, true)}
            />
          ) : view === "photos" && (at || choosing) ? (
            <>
              {choosing && <AlbumPicker bar {...picker} />}
              {at && (
                <PlaceButton
                  label={[!choosing && title !== t("nav.photos") && title, at]
                    .filter(Boolean)
                    .join(" · ")}
                  aria-label={`${t("photos.goToDate")}: ${at}`}
                  aria-haspopup="dialog"
                  onClick={() => setPickingDate(true)}
                />
              )}
            </>
          ) : view === "photos" ? (
            title
          ) : (
            t(VIEW_KEYS[view])
          )
        }
        main={{
          label: t("photos.upload"),
          shortLabel: t("photos.uploadShort"),
          icon: Upload,
          pending: upload.isPending,
          onSelect: adding.open,
        }}
        extra={
          view === "photos" &&
          shown.total > 0 &&
          !selecting && {
            label: t("photos.select"),
            icon: ListChecks,
            onSelect: () => setSelecting(true),
            barOnly: true,
          }
        }
        selecting={selecting && { label: t("photos.cancel"), onCancel: () => setSelecting(false) }}
        actions={[
          view === "photos" &&
            shown.total > 0 &&
            !q && {
              label: t("photos.goToDate"),
              icon: CalendarSearch,
              onSelect: () => setPickingDate(true),
            },
          view === "photos" &&
            shown.total > 0 && {
              label: t("slideshow.play"),
              icon: Play,
              onSelect: () => setSlideshow(true),
            },
          {
            label: t("photos.newAlbum"),
            icon: FolderPlus,
            onSelect: () => setAlbumDialog({ mode: "new", parentId: null }),
          },
          {
            label: t("photoSettings.open"),
            icon: Settings2,
            separated: true,
            onSelect: () => userSettings.open("photos"),
          },
        ]}
        search={
          searchSource !== "off" && {
            value: text,
            onChange: searchFor,
            label: t("photos.search"),
            field: searchField,
          }
        }
      />

      <div className="grid grid-cols-[minmax(0,1fr)] gap-3 px-1">
        <div className="flex flex-wrap items-center gap-2 sm:flex-nowrap">
          {!searching && (
            <Tabs
              value={view}
              onValueChange={(v) => setView(v as View)}
              className="min-w-0 max-sm:order-2 max-sm:flex-1"
            >
              <TabsList
                aria-label={t("photos.views")}
                className="max-w-full justify-start overflow-x-auto [scrollbar-width:none]"
              >
                {VIEWS.filter(
                  (v) =>
                    // Only there while something waits, or while the member sorts the last one.
                    (v !== "documents" || papers.length > 0 || view === "documents") &&
                    (v !== "blurry" || blurry.length > 0 || view === "blurry") &&
                    (!photoSettings ||
                      ((v !== "people" || (photoSettings.analysis && photoSettings.people)) &&
                        (v !== "places" || photoSettings.places) &&
                        (v !== "events" || photoSettings.events.on) &&
                        (v !== "duplicates" || photoSettings.duplicates))),
                ).map((v) => (
                  <TabsTrigger key={v} value={v}>
                    {t(VIEW_KEYS[v])}
                    {v === "documents" && papers.length > 0 && (
                      <span className="tabular-nums opacity-60">{papers.length}</span>
                    )}
                    {v === "blurry" && blurry.length > 0 && (
                      <span className="tabular-nums opacity-60">{blurry.length}</span>
                    )}
                  </TabsTrigger>
                ))}
              </TabsList>
            </Tabs>
          )}
          {searchSource !== "off" && (
            <search className="w-full transition-[width] duration-200 motion-reduce:transition-none max-sm:order-1 sm:ml-auto sm:w-72 sm:shrink-0 lg:focus-within:w-96">
              <form
                className="relative"
                onSubmit={(e) => {
                  e.preventDefault();
                  setView("photos");
                }}
              >
                <Search
                  className="pointer-events-none absolute top-1/2 left-3.5 size-4 -translate-y-1/2 text-muted-foreground"
                  aria-hidden
                />
                <Input
                  type="search"
                  value={text}
                  ref={searchField}
                  onChange={(e) => searchFor(e.target.value)}
                  placeholder={t(
                    searchSource === "local"
                      ? "photos.searchPlaceholder"
                      : "photos.searchPlaceholderSimple",
                  )}
                  aria-label={t("photos.search")}
                  className="rounded-full pr-12 pl-11 [&::-webkit-search-cancel-button]:hidden"
                />
                {text && (
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    data-compact
                    className="absolute top-1/2 right-1 size-(--control-xs) -translate-y-1/2 rounded-full"
                    onClick={() => setText("")}
                    aria-label={t("photos.clearSearch")}
                  >
                    <X />
                  </Button>
                )}
              </form>
            </search>
          )}
          {view === "photos" && shown.total > 0 && (
            <div
              className={cn(
                "flex shrink-0 gap-1 max-sm:order-3",
                (searching || searchSource === "off") && "max-sm:ml-auto",
                searchSource === "off" && "ml-auto",
              )}
            >
              <Button
                variant={selecting ? "secondary" : "ghost"}
                aria-pressed={selecting}
                onClick={() => setSelecting(!selecting)}
              >
                {selecting ? <X /> : <ListChecks />}
                {selecting ? t("photos.cancel") : t("photos.select")}
              </Button>
            </div>
          )}
        </div>
        {filters.length > 0 && (
          <div className="flex flex-wrap items-center gap-2">
            {filters.map((f) => (
              <span
                key={f.key}
                className="inline-flex h-(--control-sm) items-center gap-1 rounded-full bg-primary pr-1 pl-3.5 text-sm text-primary-foreground"
              >
                <span className="first-letter:uppercase">{f.label}</span>
                <button
                  type="button"
                  data-compact
                  className="grid size-(--control-xs) place-items-center rounded-full hover:bg-white/15"
                  onClick={f.clear}
                  aria-label={t("photos.removeFilter", { name: f.label })}
                >
                  <X className="size-3.5" />
                </button>
              </span>
            ))}
            {person && <PersonActions person={person} onChange={setPerson} />}
            {event && (
              <Button
                variant="outline"
                className="h-(--control-sm) rounded-full px-4"
                disabled={createAlbum.isPending || addToAlbum.isPending || shown.total === 0}
                onClick={makeAlbum}
              >
                <FolderPlus />
                {t("photos.makeAlbum")}
              </Button>
            )}
          </div>
        )}
      </div>

      <AnalysisNote />

      {support?.video === false && shown.videos > 0 && (
        <p className="panel flex items-start gap-3 p-(--panel-pad) text-sm text-muted-foreground">
          <Film className="mt-0.5 size-4 shrink-0" aria-hidden />
          {t("photos.noFfmpeg")}
        </p>
      )}

      {view === "people" && !searching ? (
        <PeopleView onOpen={(p) => open({ person: p })} />
      ) : view === "places" && !searching ? (
        <PlacesView
          onOpen={(p) => open({ place: p.city })}
          onAlbum={(p) => albumOf(p.city, { place: p.city })}
        />
      ) : view === "events" && !searching ? (
        <EventsView
          onOpen={(e) => open({ event: e })}
          onAlbum={(e) => albumOf(eventLabel(e, i18n.language), eventSearch(e))}
        />
      ) : view === "duplicates" && !searching ? (
        <DuplicatesView />
      ) : view === "blurry" && !searching ? (
        <BlurryView />
      ) : view === "documents" && !searching ? (
        <DocumentsView />
      ) : (
        <>
          {albumId && !searching && <VisitorPhotosPanel albumId={albumId} />}
          {children.length > 0 && !searching && (
            <section
              aria-label={t("photos.subAlbums")}
              className="grid grid-cols-2 gap-3 px-1 sm:grid-cols-3 lg:grid-cols-5"
            >
              {children.map((a) => (
                <ItemMenu key={a.id} actions={albumActions(a, () => setAlbumId(a.id))}>
                  <div>
                    <AlbumTile album={a} onOpen={() => setAlbumId(a.id)} />
                  </div>
                </ItemMenu>
              ))}
            </section>
          )}

          {loading ? (
            <div
              className="grid"
              style={{
                gap: grid.gap,
                gridTemplateColumns: `repeat(${grid.columns}, minmax(0, 1fr))`,
              }}
            >
              {Array.from({ length: 12 }, (_, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: static placeholders
                <Skeleton key={i} className="aspect-square rounded-xl" />
              ))}
            </div>
          ) : shown.total === 0 ? (
            children.length > 0 ? null : (
              <section className="panel">
                {searching ? (
                  <p className="px-6 py-14 text-center text-muted-foreground">
                    {t("photos.noMatches")}
                  </p>
                ) : filtered ? (
                  <p className="px-6 py-14 text-center text-muted-foreground">
                    {t("photos.noResults")}
                  </p>
                ) : (
                  <div className="flex flex-col items-center gap-4 px-6 py-16 text-center">
                    <span className="tile size-14" style={tileStyle("photos")}>
                      <Images className="size-6" strokeWidth={1.5} />
                    </span>
                    <div>
                      <p className="text-lg font-medium">{t("photos.emptyTitle")}</p>
                      <p className="mx-auto mt-1 max-w-sm text-muted-foreground">
                        {t("photos.emptyBody")}
                      </p>
                    </div>
                    <Button
                      variant="outline"
                      className="h-11 rounded-full px-5"
                      onClick={adding.open}
                    >
                      <Upload />
                      {t("photos.upload")}
                    </Button>
                  </div>
                )}
              </section>
            )
          ) : (
            <Timeline
              // Another album or search is another timeline.
              key={JSON.stringify([query, grouping])}
              ref={timelineRef}
              photos={shown}
              size={prefs?.grid}
              label={t("photos.search")}
              onPlace={setPlaceKey}
            >
              {(p, i) => (
                <ItemMenu key={p.id} actions={photoActions(p, i)} disabled={selecting}>
                  <li data-index={i}>
                    <Thumb
                      photo={p}
                      selecting={selecting}
                      selected={selected.has(p.id)}
                      onClick={(e) => {
                        const how = pickMode(e, selecting);
                        if (how) void pick(p.id, i, how);
                        else setOpenIndex(i);
                      }}
                    />
                  </li>
                </ItemMenu>
              )}
            </Timeline>
          )}
        </>
      )}

      {picked.value && (
        <div
          data-leaving={picked.leaving || undefined}
          inert={picked.leaving}
          className={cn(
            "moves fixed inset-x-0 bottom-24 z-30 flex justify-center px-4 lg:bottom-28",
            picked.leaving
              ? "pointer-events-none translate-y-8 opacity-0"
              : "motion-safe:starting:translate-y-8 motion-safe:starting:opacity-0",
          )}
        >
          <div className="flex items-center gap-2 rounded-full bg-popover p-1.5 pl-4 shadow-lg ring-1 ring-border">
            <span className="text-sm tabular-nums">
              {t("photos.selected", { count: picked.value.size })}
            </span>
            {albums.length > 0 && (
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <Button variant="ghost" className="h-(--control-sm) rounded-full px-4">
                    <FolderPlus />
                    {t("photos.addToAlbum")}
                  </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="center" className="max-h-80">
                  {albumOptions(albums).map(({ album: a, path }) => (
                    <DropdownMenuItem
                      key={a.id}
                      onSelect={() =>
                        addToAlbum.mutate(
                          { id: a.id, photo_ids: [...selected] },
                          {
                            onSuccess: () => {
                              toast.success(t("photos.addedToAlbum", { name: a.name }));
                              setSelecting(false);
                            },
                            onError: (e) => toast.error(errorMessage(e, t)),
                          },
                        )
                      }
                    >
                      {path}
                    </DropdownMenuItem>
                  ))}
                </DropdownMenuContent>
              </DropdownMenu>
            )}
            <Button
              variant="ghost"
              className="h-(--control-sm) rounded-full px-4"
              onClick={() => setFiling([...selected])}
            >
              <FolderInput />
              {t("photos.moveToAlbum")}
            </Button>
            <Button
              variant="destructive-ghost"
              className="h-(--control-sm) rounded-full px-4"
              onClick={() => setDeleting([...selected])}
            >
              <Trash2 />
              {t("photos.delete")}
            </Button>
          </div>
        </div>
      )}

      {adding.element}

      <DateDialog
        photos={shown}
        open={pickingDate}
        onOpenChange={setPickingDate}
        onPick={(i) => timelineRef.current?.goTo(i)}
      />
      <PhotoViewer
        photos={alone ? loadedPhotos([alone], []) : shown}
        index={alone ? 0 : openIndex}
        album={album}
        albums={albums}
        prefs={prefs}
        onIndex={setOpenIndex}
        onClose={() => {
          setOpenIndex(null);
          setAlone(null);
        }}
        onDelete={(id) => {
          deleteButton.current = document.activeElement;
          setDeleting([id]);
        }}
        onPerson={(id) => {
          const p = people.find((x) => x.id === id);
          if (!p) return;
          setOpenIndex(null);
          setAlone(null);
          open({ person: p });
        }}
      />
      {slideshow && (
        <Slideshow
          photos={shown}
          seconds={prefs?.slideshow_seconds ?? 5}
          videos={prefs?.slideshow_videos ?? true}
          sound={prefs?.video_sound ?? false}
          onClose={() => setSlideshow(false)}
        />
      )}
      <AlbumDialog
        state={albumDialog}
        albums={albums}
        defaultSpace={target}
        onClose={() => setAlbumDialog(null)}
        onCreated={(id) => setAlbumId(id)}
      />
      <FileDialog
        photoIds={filing}
        albums={albums}
        initialAlbum={albumId ?? null}
        onClose={() => setFiling(null)}
        onDone={() => setSelecting(false)}
      />
      <AddPersonDialog photoId={naming} onClose={() => setNaming(null)} />
      <CompressDialog item={compressing} onClose={() => setCompressing(null)} />
      {share.dialog}
      <Dialog open={!!deleting} onOpenChange={(o) => !o && setDeleting(null)}>
        <DialogContent
          onCloseAutoFocus={() => {
            if (deleteButton.current instanceof HTMLElement) deleteButton.current.focus();
            deleteButton.current = null;
          }}
        >
          <DialogHeader>
            <DialogTitle>{t("photos.deleteConfirm", { count: deleting?.length ?? 0 })}</DialogTitle>
            <DialogDescription className="sr-only">{t("photos.delete")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" className="rounded-full" onClick={() => setDeleting(null)}>
              {t("photos.cancel")}
            </Button>
            <Button
              variant="destructive"
              className="rounded-full px-6"
              disabled={del.isPending}
              onClick={() => void deleteConfirmed()}
            >
              {t("photos.delete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

/**
 * A square thumbnail with the icon of its space unless it is the member's own, and the space's name on
 * hover or focus.
 */
function Thumb({
  photo,
  selecting,
  selected,
  onClick,
}: {
  photo: Photo;
  selecting: boolean;
  selected: boolean;
  onClick: (e: MouseEvent | KeyboardEvent) => void;
}) {
  const { t, i18n } = useTranslation();
  const img = usePhotoImage(photo.id, true, photoVersion(photo));
  const when = new Date(photo.taken_at ?? photo.created_at).toLocaleDateString(i18n.language, {
    day: "numeric",
    month: "long",
    year: "numeric",
  });
  const { space } = useSpaceOf()(photo.space_id);
  const marked = useIsMarked()(photo.space_id);
  const nameOf = useSpaceName();
  const audience = useAudience();
  const label = [
    photo.taken_at ? t("photos.taken", { date: when }) : t("photos.added", { date: when }),
    photo.kind === "video" &&
      t("photos.videoLength", { duration: formatDuration(photo.duration_ms ?? 0) }),
    photo.kind === "live" && t("photos.livePhoto"),
    space && `${nameOf(space)} · ${audience(space)}`,
    photo.awaiting_approval && t("spaces.awaiting"),
  ]
    .filter(Boolean)
    .join(", ");
  const picture = (
    <PhotoPicture
      key={photo.id}
      blob={img.data}
      hash={photo.thumbhash}
      fallback={<Skeleton className="size-full rounded-none" />}
      className={cn(
        "transition duration-300 group-hover:scale-[1.03]",
        selected && "scale-95 rounded-lg",
      )}
    />
  );
  return (
    <button
      type="button"
      onClick={onClick}
      {...pickKeys(onClick)}
      aria-pressed={selecting ? selected : undefined}
      aria-label={label}
      data-arrow-item
      className={cn(
        "group relative block aspect-square w-full overflow-hidden rounded-xl bg-secondary",
        selected && "ring-3 ring-primary",
      )}
    >
      {img.data ? (
        picture
      ) : photo.status === "failed" ? (
        <span className="grid size-full place-items-center p-2 text-center text-xs text-muted-foreground">
          {t("photos.failed")}
        </span>
      ) : img.isError && photo.kind === "video" ? (
        <span className="grid size-full place-items-center text-muted-foreground">
          <Film className="size-6" strokeWidth={1.5} aria-hidden />
        </span>
      ) : (
        picture
      )}
      {/* A light shade in the corner keeps the icons readable on a bright picture. */}
      {(marked || photo.awaiting_approval) && (
        <span
          className="pointer-events-none absolute bottom-0 left-0 size-14 bg-radial-[at_0%_100%] from-black/45 to-transparent to-70%"
          aria-hidden
        />
      )}
      <span className="pointer-events-none absolute bottom-1.5 left-1.5 flex max-w-[65%] items-center gap-1 text-white">
        {photo.awaiting_approval && (
          <span className="grid size-5 shrink-0 place-items-center">
            <Clock className="size-3.5" aria-hidden />
          </span>
        )}
        {marked && space && (
          <span
            className={cn(
              "flex h-5 min-w-0 items-center gap-1 rounded-full px-1 transition group-hover:bg-black/60 group-hover:px-1.5 group-focus-visible:bg-black/60 group-focus-visible:px-1.5",
            )}
          >
            <SpaceIcon space={space} className="text-white" />
            <span className="hidden truncate text-[11px] font-medium group-hover:inline group-focus-visible:inline">
              {nameOf(space)}
            </span>
          </span>
        )}
      </span>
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
      {selecting && (
        <span
          className={cn(
            "absolute top-1.5 right-1.5 grid size-6 place-items-center rounded-full ring-2 ring-white",
            selected ? "bg-primary text-primary-foreground" : "bg-black/25",
          )}
          aria-hidden
        >
          {selected && <Check className="size-3.5" />}
        </span>
      )}
    </button>
  );
}
