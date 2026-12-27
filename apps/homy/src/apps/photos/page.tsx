import {
  type Album,
  albumOptions,
  albumTrail,
  downloadName,
  eventSearch,
  formatDuration,
  isPhotoFile,
  isSearch,
  loadedPhotos,
  type Person,
  PHOTO_ACCEPT,
  type Photo,
  type PhotoEvent,
  type PhotoList,
  type PhotoPreferences,
  type PhotoSearch,
  pairLivePhotos,
  photoSection,
  type Space,
  sectionLabel,
  subAlbums,
  topAlbums,
  useAddToAlbum,
  useAiSettings,
  useAlbumFromSearch,
  useAlbums,
  useAttachMotion,
  useBlurryPhotos,
  useCanManagePeople,
  useCreateAlbum,
  useCurrentHousehold,
  useDefaultSpace,
  useDeleteAlbum,
  useDeletePhoto,
  useDocumentSuggestions,
  useDownloadPhoto,
  useFilePhotos,
  useMovePhoto,
  useOwnership,
  usePeople,
  usePhotoImage,
  usePhotoPreferences,
  usePhotoSearch,
  usePhotoSettings,
  usePhotoSupport,
  usePhotoTimeline,
  useRemoveFromAlbum,
  useSpaceOf,
  useUploadPhoto,
  useVideoUrl,
} from "@homy/core";
import { cn } from "cn";
import {
  CalendarSearch,
  Check,
  ChevronLeft,
  ChevronRight,
  Clock,
  Download,
  Expand,
  Film,
  FolderInput,
  FolderPlus,
  Images,
  Info,
  ListChecks,
  Loader2,
  Lock,
  MoreHorizontal,
  Pencil,
  Play,
  Radio,
  Search,
  Settings2,
  Share2,
  Shrink,
  Trash2,
  Upload,
  UserPlus,
  Users,
  X,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useAddFiles, useSpaceInside } from "@/components/add-files-dialog";
import { useObjectUrl } from "@/components/file-preview";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { PageHeader, PlaceButton } from "@/components/page-bar";
import { SpaceGlyph } from "@/components/space-look";
import {
  HiddenSpacesNote,
  ShareDialog,
  SpaceMark,
  useAudience,
  useShareAction,
  useSpaceLabel,
  useSpaceName,
} from "@/components/spaces";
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
import { tileStyle } from "@/lib/modules";
import { useLeaving } from "@/lib/motion";
import { useOpenParam } from "@/lib/open-param";
import { useUserSettings } from "@/lib/user-settings";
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
  PhotoInsights,
  PlacesView,
  personName,
} from "./insights";
import { Slideshow } from "./slideshow";
import { DateDialog, Timeline, type TimelineHandle, useGrid } from "./timeline";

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
  const { t, i18n } = useTranslation();
  const [albumId, setAlbumId] = useState<string | undefined>();
  const [openIndex, setOpenIndex] = useState<number | null>(null);
  const [selecting, setSelecting] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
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
  const albums = useAlbums().data ?? [];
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
  // A link asks for a photo: open it in the lightbox once the timeline has it.
  const linked = useOpenParam("/photos", "photos");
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
  // Added in an album (or my default album): filed there.
  const into = album ?? albums.find((a) => a.id === prefs?.default_album);
  const trail = albumTrail(albums, albumId);
  const children = albumId ? subAlbums(albums, albumId) : [];

  const grid = useGrid(prefs?.grid);

  // Leaving selection mode, or changing what is shown, clears the selection.
  // biome-ignore lint/correctness/useExhaustiveDependencies: reset on filter changes
  useEffect(() => setSelected(new Set()), [selecting, albumId, q, person, place, event]);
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
          : (album?.name ?? t("nav.photos"));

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

  const toggle = (id: string) =>
    setSelected((s) => {
      const next = new Set(s);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const deleteConfirmed = async () => {
    for (const id of deleting ?? []) {
      try {
        await del.mutateAsync(id);
      } catch (err) {
        toast.error(errorMessage(err, t));
      }
    }
    setDeleting(null);
    setSelecting(false);
  };

  // What a photo's context menu (right click, long press) offers.
  const share = useShareAction();
  const photoActions = (p: Photo, i: number): ItemActions => {
    const family = ownership(p.space_id) === "family";
    return [
      { label: t("itemMenu.open"), icon: Expand, onSelect: () => setOpenIndex(i) },
      {
        label: t("photos.download"),
        icon: Download,
        onSelect: () => void downloadPhoto(p),
      },
      !p.awaiting_approval && {
        label: family ? t("spaces.moveToMine") : t("spaces.moveToFamily"),
        icon: family ? Lock : Users,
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
      !p.awaiting_approval &&
        share.action({ kind: "photo", id: p.id, name: p.filename, spaceId: p.space_id }),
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

  // What an album's context menu offers.
  const albumActions = (a: Album): ItemActions => [
    { label: t("itemMenu.open"), icon: Expand, onSelect: () => setAlbumId(a.id) },
    {
      label: t("photos.editAlbum"),
      icon: Pencil,
      onSelect: () => setAlbumDialog({ mode: "edit", album: a }),
    },
    share.action({ kind: "album", id: a.id, name: a.name, spaceId: a.space_id }),
    share.space({ kind: "album", id: a.id, name: a.name, spaceId: a.space_id }),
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
              setAlbumId(a.parent_id ?? undefined);
            toast.success(t("photos.deleteAlbumHint"));
          },
          onError: (e) => toast.error(errorMessage(e, t)),
        }),
    },
  ];

  const filtered = !!albumId;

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
        subtitle={
          <>
            {view === "photos" &&
              !loading &&
              (shown.total > 0 || children.length === 0 || searching) && (
                <p className="mt-1 text-sm text-muted-foreground tabular-nums">
                  {searching
                    ? t("photos.results", { count: shown.total })
                    : t("photos.count", { count: shown.total })}
                </p>
              )}
            <HiddenSpacesNote className="mt-1" />
          </>
        }
        place={
          view === "photos" && placeKey && !q && shown.total > 0 ? (
            <PlaceButton
              label={[title !== t("nav.photos") && title, sectionLabel(placeKey, i18n.language)]
                .filter(Boolean)
                .join(" · ")}
              aria-label={`${t("photos.goToDate")}: ${sectionLabel(placeKey, i18n.language)}`}
              aria-haspopup="dialog"
              onClick={() => setPickingDate(true)}
            />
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
        {view === "photos" && !searching && (
          <nav
            aria-label={t("photos.albums")}
            // The padding leaves room for the focus outline, which scrolling would cut.
            className="relative -m-1 flex items-center gap-2 overflow-x-auto p-1 [scrollbar-width:thin]"
          >
            <Chip active={!albumId} onClick={() => setAlbumId(undefined)}>
              {t("photos.timeline")}
            </Chip>
            {topAlbums(albums).map((a) => (
              <ItemMenu key={a.id} actions={albumActions(a)}>
                <span className="contents">
                  <Chip active={a.id === trail[0]?.id} onClick={() => setAlbumId(a.id)}>
                    {a.name}
                    <SpaceMark still quiet name="never" spaceId={a.space_id} />
                    {(a.photo_count > 0 || a.album_count === 0) && (
                      <span className="tabular-nums opacity-60">{a.photo_count}</span>
                    )}
                  </Chip>
                </span>
              </ItemMenu>
            ))}
            {album && (
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <Button
                    variant="ghost"
                    size="icon"
                    className="size-(--control-sm) shrink-0 rounded-full"
                    aria-label={album.name}
                  >
                    <MoreHorizontal />
                  </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="start">
                  <DropdownMenuItem onSelect={() => setAlbumDialog({ mode: "edit", album })}>
                    {t("photos.editAlbum")}
                  </DropdownMenuItem>
                  <DropdownMenuItem
                    onSelect={() => setAlbumDialog({ mode: "new", parentId: album.id })}
                  >
                    {t("photos.newSubAlbum")}
                  </DropdownMenuItem>
                  <DeleteAlbumItem
                    album={album}
                    onDeleted={() => setAlbumId(album.parent_id ?? undefined)}
                  />
                </DropdownMenuContent>
              </DropdownMenu>
            )}
          </nav>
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
          {children.length > 0 && !searching && (
            <section
              aria-label={t("photos.subAlbums")}
              className="grid grid-cols-2 gap-3 px-1 sm:grid-cols-3 lg:grid-cols-5"
            >
              {children.map((a) => (
                <ItemMenu key={a.id} actions={albumActions(a)}>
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
                      onClick={() => (selecting ? toggle(p.id) : setOpenIndex(i))}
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
              variant="ghost"
              className="h-(--control-sm) rounded-full px-4 text-destructive"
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
      <Lightbox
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
        onCreated={setAlbumId}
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
        <DialogContent className="sm:max-w-sm">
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

function Chip({
  active,
  onClick,
  children,
}: {
  active?: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-pressed={active}
      className={cn(
        "inline-flex h-(--control-sm) shrink-0 items-center gap-2 rounded-full px-4 text-sm whitespace-nowrap transition-colors",
        active ? "bg-primary text-primary-foreground" : "bg-secondary hover:bg-accent",
      )}
    >
      {children}
    </button>
  );
}

/**
 * A square thumbnail. Mine is the normal space and shows nothing; another space shows its icon, and
 * its name on hover or focus.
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
  onClick: () => void;
}) {
  const { t, i18n } = useTranslation();
  const img = usePhotoImage(photo.id, true, photo.status);
  const url = useObjectUrl(img.data);
  const when = new Date(photo.taken_at ?? photo.created_at).toLocaleDateString(i18n.language, {
    day: "numeric",
    month: "long",
    year: "numeric",
  });
  const { space, ownership } = useSpaceOf()(photo.space_id);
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
  return (
    <button
      type="button"
      onClick={onClick}
      aria-pressed={selecting ? selected : undefined}
      aria-label={label}
      data-arrow-item
      className={cn(
        "group relative block aspect-square w-full overflow-hidden rounded-xl bg-secondary",
        selected && "ring-3 ring-primary",
      )}
    >
      {url ? (
        <img
          src={url}
          alt=""
          className={cn(
            "size-full object-cover transition duration-300 group-hover:scale-[1.03]",
            selected && "scale-95 rounded-lg",
          )}
          draggable={false}
        />
      ) : photo.status === "failed" ? (
        <span className="grid size-full place-items-center p-2 text-center text-xs text-muted-foreground">
          {t("photos.failed")}
        </span>
      ) : img.isError && photo.kind === "video" ? (
        <span className="grid size-full place-items-center text-muted-foreground">
          <Film className="size-6" strokeWidth={1.5} aria-hidden />
        </span>
      ) : (
        <Skeleton className="size-full rounded-none" />
      )}
      {/* A light shade in the corner keeps the icons readable on a bright picture. */}
      {((space && ownership !== "mine") || photo.awaiting_approval) && (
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
        {space && (
          <span
            className={cn(
              "flex h-5 min-w-0 items-center gap-1 rounded-full px-1 transition group-hover:bg-black/60 group-hover:px-1.5 group-focus-visible:bg-black/60 group-focus-visible:px-1.5",
              ownership === "mine" &&
                "opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100",
            )}
          >
            <SpaceGlyph space={space} />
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

function Lightbox({
  photos,
  index,
  album,
  albums,
  prefs,
  onIndex,
  onClose,
  onPerson,
}: {
  photos: PhotoList;
  index: number | null;
  album?: Album;
  albums: Album[];
  prefs?: PhotoPreferences;
  onIndex: (i: number) => void;
  onClose: () => void;
  onPerson: (personId: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const photo = index != null ? photos.photoAt(index) : undefined;
  const full = usePhotoImage(photo?.id ?? null, false, photo?.status);
  const thumb = usePhotoImage(photo?.id ?? null, true, photo?.status);
  const url = useObjectUrl(full.data ?? thumb.data);
  const moving = photo?.kind === "video" || photo?.kind === "live";
  const stream = useVideoUrl(moving && photo ? photo.id : null);
  const del = useDeletePhoto();
  const remove = useRemoveFromAlbum();
  const [sharing, setSharing] = useState<Photo | null>(null);
  const go = (d: number) => {
    if (index == null) return;
    const next = index + d;
    if (next >= 0 && next < photos.total) onIndex(next);
  };
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const when = photo
    ? new Date(photo.taken_at ?? photo.created_at).toLocaleString(i18n.language, {
        dateStyle: "long",
        timeStyle: photo.taken_at ? "short" : undefined,
      })
    : "";

  const [details, setDetails] = useState(prefs?.details ?? true);
  useEffect(() => setDetails(prefs?.details ?? true), [prefs?.details]);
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

  return (
    <Dialog open={index != null && index < photos.total} onOpenChange={(o) => !o && onClose()}>
      <DialogContent
        className="grid h-[calc(100dvh-2rem)] max-w-[calc(100%-2rem)] grid-rows-[minmax(0,1fr)_auto] gap-3 bg-neutral-950 p-3 text-white ring-white/10 sm:max-w-[calc(100%-4rem)] lg:max-w-6xl [&_[data-slot=dialog-close]]:text-white [&_[data-slot=dialog-close]]:hover:bg-white/10"
        onKeyDown={(e) => {
          // Not the arrows of a dialog or a card opened from here.
          if (!e.currentTarget.contains(e.target as Node)) return;
          if (e.key === "ArrowLeft") go(-1);
          if (e.key === "ArrowRight") go(1);
        }}
      >
        <DialogTitle className="sr-only">
          {photo?.taken_at ? t("photos.taken", { date: when }) : t("photos.added", { date: when })}
        </DialogTitle>
        <DialogDescription className="sr-only">{photo?.filename}</DialogDescription>
        <div className="relative grid min-h-0 grid-cols-[minmax(0,1fr)] grid-rows-[minmax(0,1fr)] place-items-center">
          {photo?.kind === "video" ? (
            stream.data ? (
              <video
                key={photo.id}
                src={stream.data}
                poster={url}
                controls
                autoPlay
                muted={!prefs?.video_sound}
                playsInline
                className="max-h-full max-w-full rounded-lg"
              />
            ) : stream.isError ? (
              <p className="max-w-sm text-center text-sm text-white/70">{t("photos.cantPlay")}</p>
            ) : (
              <Loader2 className="size-6 animate-spin opacity-60" />
            )
          ) : photo?.kind === "live" && url ? (
            <LivePhoto
              key={photo.id}
              still={url}
              motion={stream.data}
              mode={prefs?.live ?? "hover"}
            />
          ) : url ? (
            <img src={url} alt="" className="max-h-full max-w-full rounded-lg object-contain" />
          ) : (
            <Loader2 className="size-6 animate-spin opacity-60" />
          )}
          {index != null && index > 0 && (
            <Button
              variant="ghost"
              size="icon"
              className="absolute top-1/2 left-1 size-11 -translate-y-1/2 rounded-full bg-black/40 text-white hover:bg-black/60 hover:text-white"
              onClick={() => go(-1)}
              aria-label={t("photos.previous")}
            >
              <ChevronLeft />
            </Button>
          )}
          {index != null && index < photos.total - 1 && (
            <Button
              variant="ghost"
              size="icon"
              className="absolute top-1/2 right-1 size-11 -translate-y-1/2 rounded-full bg-black/40 text-white hover:bg-black/60 hover:text-white"
              onClick={() => go(1)}
              aria-label={t("photos.next")}
            >
              <ChevronRight />
            </Button>
          )}
        </div>
        {photo && (
          <div className="grid gap-2">
            {details && <PhotoInsights photo={photo} onPerson={onPerson} />}
            <div className="flex flex-wrap items-center gap-2 px-1">
              <div className="mr-auto min-w-0">
                <p className="text-sm">
                  {photo.taken_at
                    ? t("photos.taken", { date: when })
                    : t("photos.added", { date: when })}
                </p>
                <p className="mt-1 flex flex-wrap items-center gap-1.5 text-xs text-white/60">
                  <SpaceMark
                    name="always"
                    spaceId={photo.space_id}
                    item={
                      photo.awaiting_approval
                        ? undefined
                        : { kind: "photo", id: photo.id, name: photo.filename }
                    }
                    className="text-white/80 hover:bg-white/10 hover:text-white"
                  />
                  {photo.awaiting_approval && ` · ${t("spaces.awaiting")}`}
                  {photo.width && photo.height ? ` · ${photo.width} × ${photo.height}` : ""}
                  {photo.kind === "video" && photo.duration_ms != null
                    ? ` · ${formatDuration(photo.duration_ms)}`
                    : ""}
                  {photo.home_album_id && albumTrail(albums, photo.home_album_id).length > 0
                    ? ` · ${albumTrail(albums, photo.home_album_id)
                        .map((a) => a.name)
                        .join(" › ")}`
                    : ""}
                </p>
              </div>
              {!photo.awaiting_approval && (
                <Button
                  variant="ghost"
                  className="h-(--control-sm) rounded-full px-4 text-white hover:bg-white/10 hover:text-white"
                  onClick={() => setSharing(photo)}
                >
                  <Share2 />
                  {t("spaces.share")}
                </Button>
              )}
              {album && (
                <Button
                  variant="ghost"
                  className="h-(--control-sm) rounded-full px-4 text-white hover:bg-white/10 hover:text-white"
                  onClick={() =>
                    remove.mutate(
                      { id: album.id, photo_id: photo.id },
                      { onSuccess: onClose, onError },
                    )
                  }
                >
                  {t("photos.removeFromAlbum")}
                </Button>
              )}
              <Button
                variant="ghost"
                size="icon"
                className="size-(--control-sm) rounded-full text-white hover:bg-white/10 hover:text-white aria-pressed:bg-white/15"
                onClick={() => setDetails((d) => !d)}
                aria-pressed={details}
                aria-label={t("photoPrefs.detailsButton")}
              >
                <Info />
              </Button>
              <Button
                variant="ghost"
                size="icon"
                className="size-(--control-sm) rounded-full text-white hover:bg-white/10 hover:text-white"
                onClick={download}
                disabled={!full.data && !full.isError}
                aria-label={t("photos.download")}
              >
                <Download />
              </Button>
              <Button
                variant="ghost"
                size="icon"
                className="size-(--control-sm) rounded-full text-red-300 hover:bg-white/10 hover:text-red-200"
                onClick={() => del.mutate(photo.id, { onSuccess: onClose, onError })}
                aria-label={t("photos.delete")}
              >
                <Trash2 />
              </Button>
            </div>
          </div>
        )}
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

/** A Live Photo: the still, with its motion played on hover or press (as the member chose), or
 * with the Live button. */
function LivePhoto({
  still,
  motion,
  mode,
}: {
  still: string;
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
      <img src={still} alt="" className="size-full object-contain" />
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
        className="absolute top-2 left-2 flex items-center gap-1.5 rounded-full bg-black/50 px-2.5 py-1 text-xs font-medium tracking-wide text-white uppercase backdrop-blur-sm hover:bg-black/70 disabled:opacity-60"
      >
        <Radio className="size-3.5" aria-hidden />
        {t("photos.live")}
      </button>
    </div>
  );
}

function DeleteAlbumItem({ album, onDeleted }: { album: Album; onDeleted: () => void }) {
  const { t } = useTranslation();
  const del = useDeleteAlbum();
  return (
    <DropdownMenuItem
      variant="destructive"
      onSelect={() =>
        del.mutate(album.id, {
          onSuccess: () => {
            onDeleted();
            toast.success(t("photos.deleteAlbumHint"));
          },
          onError: (e) => toast.error(errorMessage(e, t)),
        })
      }
    >
      {t("photos.deleteAlbum")}
    </DropdownMenuItem>
  );
}
