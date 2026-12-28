import {
  type DuplicateGroup,
  type Person,
  type Photo,
  type PhotoEvent,
  type PhotoPlace,
  photoFacts,
  useAnswerDocument,
  useBlurryPhotos,
  useCanManagePeople,
  useDeletePhoto,
  useDocumentSuggestions,
  useIsGuest,
  useKeepBlurry,
  useMergePerson,
  useNameOnPhoto,
  usePeople,
  usePhotoAnalysis,
  usePhotoDetails,
  usePhotoDuplicates,
  usePhotoEvents,
  usePhotoImage,
  usePhotoPlaces,
  usePhotoSettings,
  useUpdateFace,
  useUpdatePerson,
} from "@homy/core";
import { cn } from "cn";
import {
  CalendarDays,
  Check,
  Copy,
  Expand,
  Eye,
  EyeOff,
  FileText,
  FolderPlus,
  ImageIcon,
  Inbox,
  MapPin,
  Merge,
  Pencil,
  ScanFace,
  Trash2,
  UserPlus,
  UserRound,
} from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useObjectUrl } from "@/components/file-preview";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { PhotoPicture } from "@/components/photo-picture";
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
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";

/** A person's display name. */
export function personName(t: (k: string) => string, p: { name?: string | null }): string {
  return p.name || t("photos.someone");
}

/** "Lisbon · 12 – 15 May 2026", or just the dates. */
export function eventLabel(e: PhotoEvent, locale: string): string {
  const f = new Intl.DateTimeFormat(locale, { day: "numeric", month: "short", year: "numeric" });
  const start = new Date(e.start);
  const end = new Date(e.end);
  const dates =
    start.toDateString() === end.toDateString() ? f.format(start) : f.formatRange(start, end);
  return e.city ? `${e.city} · ${dates}` : dates;
}

/** A photo's thumbnail cropped to a face, with some room around it; its middle without a box
 * (someone named by hand). */
export function FaceCrop({
  photoId,
  box,
  className,
}: {
  photoId: string;
  box?: number[] | null;
  className?: string;
}) {
  const img = usePhotoImage(photoId, true);
  const url = useObjectUrl(img.data);
  const [x = 0, y = 0, w = 1, h = 1] = box ?? [];
  // Zoom out around the face's centre.
  const pad = 1.7;
  const bw = Math.min(w * pad, 1);
  const bh = Math.min(h * pad, 1);
  const bx = Math.min(Math.max(x + w / 2 - bw / 2, 0), 1 - bw);
  const by = Math.min(Math.max(y + h / 2 - bh / 2, 0), 1 - bh);
  return (
    <span
      className={cn("relative block overflow-hidden rounded-full bg-secondary", className)}
      aria-hidden
    >
      {url ? (
        <img
          src={url}
          alt=""
          draggable={false}
          className={box ? "absolute max-w-none" : "size-full object-cover"}
          style={
            box
              ? {
                  width: `${100 / bw}%`,
                  height: `${100 / bh}%`,
                  left: `${(-bx / bw) * 100}%`,
                  top: `${(-by / bh) * 100}%`,
                }
              : undefined
          }
        />
      ) : (
        <Skeleton className="size-full rounded-full" />
      )}
    </span>
  );
}

function Empty({ icon: Icon, children }: { icon: typeof MapPin; children: React.ReactNode }) {
  return (
    <section className="panel flex flex-col items-center gap-3 px-6 py-14 text-center">
      <Icon className="size-6 text-muted-foreground" strokeWidth={1.5} aria-hidden />
      <p className="max-w-md text-muted-foreground">{children}</p>
    </section>
  );
}

function Loading({ round }: { round?: boolean }) {
  return (
    <div className="grid grid-cols-3 gap-4 sm:grid-cols-4 lg:grid-cols-6">
      {Array.from({ length: 6 }, (_, i) => (
        <Skeleton
          // biome-ignore lint/suspicious/noArrayIndexKey: static placeholders
          key={i}
          className={cn("aspect-square", round ? "rounded-full" : "rounded-xl")}
        />
      ))}
    </div>
  );
}

/** "Analysing photos: 40 of 120", while analysis runs. */
export function AnalysisNote() {
  const { t } = useTranslation();
  const a = usePhotoAnalysis().data;
  if (!a || a.on.length === 0 || a.analysed >= a.total) return null;
  return (
    <p className="px-2 text-sm text-muted-foreground tabular-nums" role="status">
      {t("photos.analysing", { done: a.analysed, total: a.total })}
    </p>
  );
}

// ---------------------------------------------------------------- people

export function PeopleView({ onOpen }: { onOpen: (p: Person) => void }) {
  const { t } = useTranslation();
  const [showHidden, setShowHidden] = useState(false);
  const people = usePeople(showHidden);
  const analysis = usePhotoAnalysis().data;
  const [naming, setNaming] = useState<Person | null>(null);
  const [merging, setMerging] = useState<Person | null>(null);
  const canManage = useCanManagePeople();
  const update = useUpdatePerson();
  const list = people.data ?? [];
  // What a person's context menu (right click, long press) offers.
  const personActions = (p: Person): ItemActions => [
    { label: t("itemMenu.open"), icon: Expand, onSelect: () => onOpen(p) },
    canManage && {
      label: p.name ? t("photos.renamePerson") : t("photos.namePerson"),
      icon: Pencil,
      onSelect: () => setNaming(p),
    },
    canManage && { label: t("photos.mergeInto"), icon: Merge, onSelect: () => setMerging(p) },
    canManage && {
      label: p.hidden ? t("photos.showPerson") : t("photos.hidePerson"),
      icon: p.hidden ? Eye : EyeOff,
      onSelect: () =>
        update.mutate(
          { id: p.id, hidden: !p.hidden },
          {
            onSuccess: (r) => r.hidden && toast.success(t("photos.personHidden")),
            onError: (e) => toast.error(errorMessage(e, t)),
          },
        ),
    },
  ];
  if (people.isLoading) return <Loading round />;
  if (list.length === 0 && !showHidden) {
    return (
      <Empty icon={ScanFace}>
        {analysis && !analysis.on.includes("faces")
          ? t("photos.peopleOff")
          : t("photos.peopleWaiting")}
      </Empty>
    );
  }
  return (
    <div className="grid gap-4 pb-24">
      <ul className="grid grid-cols-3 gap-x-4 gap-y-6 sm:grid-cols-4 lg:grid-cols-6">
        {list.map((p) => (
          <ItemMenu key={p.id} actions={personActions(p)}>
            <li className={cn("grid justify-items-center gap-2", p.hidden && "opacity-50")}>
              <button
                type="button"
                onClick={() => onOpen(p)}
                aria-label={`${personName(t, p)}, ${t("photos.personPhotos", { count: p.photos })}`}
                className="rounded-full transition hover:scale-[1.03]"
              >
                <FaceCrop
                  photoId={p.cover_photo_id}
                  box={p.cover_box}
                  className="size-24 sm:size-28"
                />
              </button>
              {p.name ? (
                <span className="max-w-full truncate text-sm font-medium">{p.name}</span>
              ) : !canManage ? (
                <span className="text-sm text-muted-foreground">{t("photos.someone")}</span>
              ) : (
                <button
                  type="button"
                  className="rounded text-sm text-primary hover:underline"
                  onClick={() => setNaming(p)}
                >
                  {t("photos.unnamed")}
                </button>
              )}
              <span className="-mt-1.5 text-xs text-muted-foreground tabular-nums">
                {t("photos.personPhotos", { count: p.photos })}
              </span>
            </li>
          </ItemMenu>
        ))}
      </ul>
      <Button
        variant="ghost"
        className="h-(--control-sm) justify-self-start rounded-full px-4 text-muted-foreground"
        onClick={() => setShowHidden(!showHidden)}
        aria-pressed={showHidden}
      >
        {showHidden ? t("photos.hideHidden") : t("photos.showHidden")}
      </Button>
      <NameDialog person={naming} onClose={() => setNaming(null)} />
      <MergeDialog
        person={merging}
        onClose={() => setMerging(null)}
        onMerged={() => setMerging(null)}
      />
    </div>
  );
}

export function NameDialog({ person, onClose }: { person: Person | null; onClose: () => void }) {
  const { t } = useTranslation();
  const id = useId();
  const [name, setName] = useState("");
  const update = useUpdatePerson();
  useEffect(() => setName(person?.name ?? ""), [person]);
  const save = () => {
    if (!person) return;
    update.mutate(
      { id: person.id, name: name.trim() },
      {
        onSuccess: (p) => {
          if (p.name) toast.success(t("photos.named", { name: p.name }));
          onClose();
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  };
  return (
    <Dialog open={!!person} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>
            {person?.name ? t("photos.renamePerson") : t("photos.namePerson")}
          </DialogTitle>
          <DialogDescription className="sr-only">{t("photos.namePerson")}</DialogDescription>
        </DialogHeader>
        {person && (
          <form
            className="grid gap-4"
            onSubmit={(e) => {
              e.preventDefault();
              save();
            }}
          >
            <FaceCrop
              photoId={person.cover_photo_id}
              box={person.cover_box}
              className="size-24 justify-self-center"
            />
            <div className="grid gap-2">
              <Label htmlFor={id}>{t("photos.personName")}</Label>
              <Input
                id={id}
                value={name}
                maxLength={80}
                autoFocus
                onChange={(e) => setName(e.target.value)}
              />
            </div>
            <DialogFooter>
              <Button type="button" variant="ghost" className="rounded-full" onClick={onClose}>
                {t("photos.cancel")}
              </Button>
              <Button type="submit" className="rounded-full px-6" disabled={update.isPending}>
                {t("photos.save")}
              </Button>
            </DialogFooter>
          </form>
        )}
      </DialogContent>
    </Dialog>
  );
}

/** Pick the person someone is the same as. */
export function MergeDialog({
  person,
  onClose,
  onMerged,
}: {
  person: Person | null;
  onClose: () => void;
  onMerged: (into: Person) => void;
}) {
  const { t } = useTranslation();
  const people = usePeople(true).data ?? [];
  const merge = useMergePerson();
  const others = people.filter((p) => p.id !== person?.id);
  return (
    <Dialog open={!!person} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="md">
        <DialogHeader>
          <DialogTitle>{t("photos.mergeTitle")}</DialogTitle>
          <DialogDescription>{t("photos.mergeHint")}</DialogDescription>
        </DialogHeader>
        <ul className="grid max-h-[60dvh] grid-cols-3 gap-4 overflow-y-auto p-1 sm:grid-cols-4">
          {others.map((p) => (
            <li key={p.id}>
              <button
                type="button"
                disabled={merge.isPending}
                className="grid w-full justify-items-center gap-1.5 rounded-xl p-1 text-sm hover:bg-accent"
                onClick={() =>
                  person &&
                  merge.mutate(
                    { id: person.id, into: p.id },
                    {
                      onSuccess: (kept) => {
                        toast.success(t("photos.merged"));
                        onMerged(kept);
                      },
                      onError: (e) => toast.error(errorMessage(e, t)),
                    },
                  )
                }
              >
                <FaceCrop photoId={p.cover_photo_id} box={p.cover_box} className="size-16" />
                <span className="max-w-full truncate">{personName(t, p)}</span>
              </button>
            </li>
          ))}
        </ul>
      </DialogContent>
    </Dialog>
  );
}

/** What can be done with the person whose photos are shown. */
export function PersonActions({
  person,
  onChange,
}: {
  person: Person;
  onChange: (p: Person | null) => void;
}) {
  const { t } = useTranslation();
  const [naming, setNaming] = useState(false);
  const [merging, setMerging] = useState(false);
  const update = useUpdatePerson();
  if (!useCanManagePeople()) return null;
  return (
    <div className="flex flex-wrap items-center gap-2">
      <FaceCrop photoId={person.cover_photo_id} box={person.cover_box} className="size-9" />
      <Button
        variant="outline"
        className="h-(--control-sm) rounded-full px-4"
        onClick={() => setNaming(true)}
      >
        {person.name ? t("photos.renamePerson") : t("photos.namePerson")}
      </Button>
      <Button
        variant="ghost"
        className="h-(--control-sm) rounded-full px-4"
        onClick={() => setMerging(true)}
      >
        {t("photos.mergeInto")}
      </Button>
      <Button
        variant="ghost"
        className="h-(--control-sm) rounded-full px-4"
        disabled={update.isPending}
        onClick={() =>
          update.mutate(
            { id: person.id, hidden: !person.hidden },
            {
              onSuccess: (p) => {
                if (p.hidden) toast.success(t("photos.personHidden"));
                onChange(p);
              },
              onError: (e) => toast.error(errorMessage(e, t)),
            },
          )
        }
      >
        {person.hidden ? t("photos.showPerson") : t("photos.hidePerson")}
      </Button>
      <NameDialog
        person={naming ? person : null}
        onClose={() => {
          setNaming(false);
        }}
      />
      <MergeDialog
        person={merging ? person : null}
        onClose={() => setMerging(false)}
        onMerged={(kept) => {
          setMerging(false);
          onChange(kept);
        }}
      />
    </div>
  );
}

// ---------------------------------------------------------------- places and events

function Cover({
  photoId,
  hash,
  className,
}: {
  photoId: string;
  hash?: string | null;
  className?: string;
}) {
  const img = usePhotoImage(photoId, true);
  return (
    <span className="relative block size-full">
      <PhotoPicture
        key={photoId}
        blob={img.data}
        hash={hash}
        fallback={<Skeleton className="size-full rounded-none" />}
        className={className}
      />
    </span>
  );
}

export function PlacesView({
  onOpen,
  onAlbum,
}: {
  onOpen: (p: PhotoPlace) => void;
  /** Make an album of the place's photos. */
  onAlbum: (p: PhotoPlace) => void;
}) {
  const { t } = useTranslation();
  const places = usePhotoPlaces();
  const list = places.data ?? [];
  if (places.isLoading) return <Loading />;
  if (list.length === 0) return <Empty icon={MapPin}>{t("photos.placesEmpty")}</Empty>;
  const years = (p: PhotoPlace) => {
    const a = new Date(p.first_at).getFullYear();
    const b = new Date(p.last_at).getFullYear();
    return a === b ? `${a}` : `${a}–${b}`;
  };
  return (
    <ul className="grid grid-cols-2 gap-3 pb-24 sm:grid-cols-3 lg:grid-cols-4">
      {list.map((p) => (
        <ItemMenu
          key={`${p.city}|${p.country}`}
          actions={[
            { label: t("itemMenu.open"), icon: Expand, onSelect: () => onOpen(p) },
            { label: t("photos.makeAlbum"), icon: FolderPlus, onSelect: () => onAlbum(p) },
          ]}
        >
          <li>
            <button
              type="button"
              onClick={() => onOpen(p)}
              className="group grid w-full overflow-hidden rounded-2xl bg-secondary text-left"
            >
              <span className="block aspect-[4/3] overflow-hidden">
                <Cover
                  photoId={p.cover_photo_id}
                  hash={p.cover_thumbhash}
                  className="transition duration-300 group-hover:scale-[1.03]"
                />
              </span>
              <span className="grid gap-0.5 p-3">
                <span className="truncate font-medium">{p.city}</span>
                <span className="truncate text-xs text-muted-foreground tabular-nums">
                  {p.country} · {t("photos.personPhotos", { count: p.photos })} · {years(p)}
                </span>
              </span>
            </button>
          </li>
        </ItemMenu>
      ))}
    </ul>
  );
}

export function EventsView({
  onOpen,
  onAlbum,
}: {
  onOpen: (e: PhotoEvent) => void;
  /** Make an album of the event's photos. */
  onAlbum: (e: PhotoEvent) => void;
}) {
  const { t, i18n } = useTranslation();
  const events = usePhotoEvents();
  const min = usePhotoSettings().data?.events.min_photos ?? 3;
  const list = events.data ?? [];
  if (events.isLoading) return <Loading />;
  if (list.length === 0)
    return <Empty icon={CalendarDays}>{t("photos.eventsEmpty", { count: min })}</Empty>;
  return (
    <ul className="grid gap-3 pb-24 sm:grid-cols-2 lg:grid-cols-3">
      {list.map((e) => (
        <ItemMenu
          key={e.start}
          actions={[
            { label: t("itemMenu.open"), icon: Expand, onSelect: () => onOpen(e) },
            { label: t("photos.makeAlbum"), icon: FolderPlus, onSelect: () => onAlbum(e) },
          ]}
        >
          <li>
            <button
              type="button"
              onClick={() => onOpen(e)}
              className="group grid w-full overflow-hidden rounded-2xl bg-secondary text-left"
            >
              <span
                className={cn(
                  "grid aspect-[16/9] gap-0.5 overflow-hidden",
                  e.cover_photo_ids.length > 1 && "grid-cols-2",
                  e.cover_photo_ids.length > 2 && "grid-rows-2",
                )}
              >
                {e.cover_photo_ids.map((id, i) => (
                  <span
                    key={id}
                    className={cn(
                      "block min-h-0 overflow-hidden",
                      e.cover_photo_ids.length === 3 && i === 0 && "row-span-2",
                    )}
                  >
                    <Cover photoId={id} hash={e.cover_thumbhashes[i]} />
                  </span>
                ))}
              </span>
              <span className="grid gap-0.5 p-3">
                <span className="truncate font-medium first-letter:uppercase">
                  {eventLabel(e, i18n.language)}
                </span>
                <span className="text-xs text-muted-foreground tabular-nums">
                  {t("photos.personPhotos", { count: e.photos })}
                </span>
              </span>
            </button>
          </li>
        </ItemMenu>
      ))}
    </ul>
  );
}

// ---------------------------------------------------------------- duplicates

export function DuplicatesView() {
  const { t } = useTranslation();
  const groups = usePhotoDuplicates();
  const list = groups.data ?? [];
  if (groups.isLoading) return <Loading />;
  if (list.length === 0) return <Empty icon={Copy}>{t("photos.duplicatesEmpty")}</Empty>;
  return (
    <div className="grid gap-4 pb-24">
      <p className="px-2 text-sm text-muted-foreground">{t("photos.duplicatesHint")}</p>
      <ul className="grid gap-3">
        {list.map((g) => (
          <Duplicates key={g.photos.map((p) => p.id).join()} group={g} />
        ))}
      </ul>
    </div>
  );
}

function Duplicates({ group }: { group: DuplicateGroup }) {
  const { t, i18n } = useTranslation();
  const del = useDeletePhoto();
  const [busy, setBusy] = useState(false);
  const [best, ...rest] = group.photos;
  const keepBest = () => keepOnly(best);
  const keepOnly = async (keep: Photo | undefined) => {
    setBusy(true);
    let n = 0;
    for (const p of group.photos.filter((x) => x !== keep)) {
      try {
        await del.mutateAsync(p.id);
        n++;
      } catch (e) {
        toast.error(errorMessage(e, t));
      }
    }
    setBusy(false);
    if (n) toast.success(t("photos.duplicatesDeleted", { count: n }));
  };
  const detail = (p: Photo) =>
    [
      p.width && p.height ? `${p.width} × ${p.height}` : null,
      `${(p.size_bytes / 1024 / 1024).toLocaleString(i18n.language, { maximumFractionDigits: 1 })} MB`,
    ]
      .filter(Boolean)
      .join(" · ");
  return (
    <li className="panel grid gap-3 p-3 sm:p-4">
      <ul className="flex gap-2 overflow-x-auto">
        {group.photos.map((p) => (
          <ItemMenu
            key={p.id}
            disabled={busy}
            actions={[
              { label: t("photos.keepOnly"), icon: Copy, onSelect: () => void keepOnly(p) },
              {
                label: t("photos.delete"),
                icon: Trash2,
                destructive: true,
                separated: true,
                onSelect: () =>
                  del
                    .mutateAsync(p.id)
                    .then(() => toast.success(t("photos.duplicatesDeleted", { count: 1 })))
                    .catch((e) => toast.error(errorMessage(e, t))),
              },
            ]}
          >
            <li className="grid w-28 shrink-0 gap-1 sm:w-36">
              <span className="relative block aspect-square overflow-hidden rounded-xl">
                <Cover photoId={p.id} hash={p.thumbhash} />
                {p === best && (
                  <span className="absolute top-1.5 left-1.5 rounded-full bg-primary px-2 py-0.5 text-[11px] font-medium text-primary-foreground">
                    {t("photos.best")}
                  </span>
                )}
              </span>
              <span className="truncate text-xs text-muted-foreground tabular-nums">
                {detail(p)}
              </span>
            </li>
          </ItemMenu>
        ))}
      </ul>
      <Button
        variant="outline"
        className="h-(--control-sm) justify-self-start rounded-full px-4"
        disabled={busy}
        onClick={() => void keepBest()}
      >
        {t("photos.keepBest", { count: rest.length })}
      </Button>
    </li>
  );
}

// ---------------------------------------------------------------- blurry

/** Photos where nothing is sharp: a member keeps or deletes each. */
export function BlurryView() {
  const { t } = useTranslation();
  const found = useBlurryPhotos();
  const keep = useKeepBlurry();
  const del = useDeletePhoto();
  const guest = useIsGuest();
  const busy = keep.isPending || del.isPending;
  const list = found.data ?? [];
  if (found.isLoading) return <Loading />;
  if (list.length === 0) return <Empty icon={ImageIcon}>{t("photos.blurryEmpty")}</Empty>;
  const done = (message: string) => ({
    onSuccess: () => toast.success(message),
    onError: (e: unknown) => toast.error(errorMessage(e, t)),
  });
  const keepIt = (p: Photo) => keep.mutate(p.id, done(t("photos.blurryKept")));
  const deleteIt = (p: Photo) => del.mutate(p.id, done(t("photos.blurryDeleted")));
  return (
    <div className="grid gap-4 pb-24">
      <p className="px-2 text-sm text-muted-foreground">{t("photos.blurryHint")}</p>
      <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        {list.map((p) => (
          <ItemMenu
            key={p.id}
            disabled={busy || guest}
            actions={[
              { label: t("photos.keepBlurry"), icon: Check, onSelect: () => keepIt(p) },
              {
                label: t("photos.delete"),
                icon: Trash2,
                destructive: true,
                separated: true,
                onSelect: () => deleteIt(p),
              },
            ]}
          >
            <li className="panel grid gap-3 p-3" aria-label={p.filename}>
              <span className="block aspect-[4/3] overflow-hidden rounded-xl">
                <Cover photoId={p.id} hash={p.thumbhash} />
              </span>
              <span className="truncate px-1 text-sm text-muted-foreground">{p.filename}</span>
              {!guest && (
                <div className="flex flex-wrap gap-2">
                  <Button
                    variant="outline"
                    className="h-(--control-sm) rounded-full px-4"
                    disabled={busy}
                    onClick={() => keepIt(p)}
                  >
                    {t("photos.keepBlurry")}
                  </Button>
                  <Button
                    variant="ghost"
                    className="h-(--control-sm) rounded-full px-4 text-destructive"
                    disabled={busy}
                    onClick={() => deleteIt(p)}
                  >
                    <Trash2 />
                    {t("photos.delete")}
                  </Button>
                </div>
              )}
            </li>
          </ItemMenu>
        ))}
      </ul>
    </div>
  );
}

// ---------------------------------------------------------------- documents

/** Send a photo to the Inbox or keep it, and say so. */
function useDocumentAnswer() {
  const { t } = useTranslation();
  const answer = useAnswerDocument();
  return {
    busy: answer.isPending,
    send: (id: string, document: boolean) =>
      answer.mutate(
        { id, document },
        {
          onSuccess: () => toast.success(t(document ? "photos.sentToInbox" : "photos.keptAsPhoto")),
          onError: (e) => toast.error(errorMessage(e, t)),
        },
      ),
  };
}

/** Photos that look like documents: each goes to the Inbox, or stays a photo. */
export function DocumentsView() {
  const { t } = useTranslation();
  const found = useDocumentSuggestions();
  const { busy, send } = useDocumentAnswer();
  const guest = useIsGuest();
  const list = found.data ?? [];
  if (found.isLoading) return <Loading />;
  if (list.length === 0) return <Empty icon={FileText}>{t("photos.documentsEmpty")}</Empty>;
  return (
    <div className="grid gap-4 pb-24">
      <p className="px-2 text-sm text-muted-foreground">{t("photos.documentsHint")}</p>
      <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        {list.map((p) => (
          <ItemMenu
            key={p.id}
            disabled={busy || guest}
            actions={[
              { label: t("photos.sendToInbox"), icon: Inbox, onSelect: () => send(p.id, true) },
              {
                label: t("photos.keepAsPhoto"),
                icon: ImageIcon,
                onSelect: () => send(p.id, false),
              },
            ]}
          >
            <li className="panel grid gap-3 p-3" aria-label={p.filename}>
              <span className="block aspect-[4/3] overflow-hidden rounded-xl">
                <Cover photoId={p.id} hash={p.thumbhash} />
              </span>
              <span className="truncate px-1 text-sm text-muted-foreground">{p.filename}</span>
              {!guest && (
                <div className="flex flex-wrap gap-2">
                  <Button
                    className="h-(--control-sm) rounded-full px-4"
                    disabled={busy}
                    onClick={() => send(p.id, true)}
                  >
                    <Inbox />
                    {t("photos.sendToInbox")}
                  </Button>
                  <Button
                    variant="outline"
                    className="h-(--control-sm) rounded-full px-4"
                    disabled={busy}
                    onClick={() => send(p.id, false)}
                  >
                    {t("photos.keepAsPhoto")}
                  </Button>
                </div>
              )}
            </li>
          </ItemMenu>
        ))}
      </ul>
    </div>
  );
}

// ---------------------------------------------------------------- one photo

/** Say who is in a photo: someone already known, or a new name. */
export function AddPersonDialog({
  photoId,
  onClose,
}: {
  photoId: string | null;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const [name, setName] = useState("");
  const people = usePeople(false).data ?? [];
  const add = useNameOnPhoto();
  useEffect(() => {
    if (photoId) setName("");
  }, [photoId]);
  const typed = name.trim().toLowerCase();
  const known = people.filter((p) => p.name?.toLowerCase().includes(typed));
  const save = (who: { person_id: string } | { name: string }, shown: string) => {
    if (!photoId) return;
    add.mutate(
      { id: photoId, ...who },
      {
        onSuccess: () => {
          toast.success(t("photos.addPersonDone", { name: shown }));
          onClose();
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  };
  return (
    <Dialog open={!!photoId} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("photos.whoIsIt")}</DialogTitle>
          <DialogDescription>{t("photos.addPersonHint")}</DialogDescription>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (typed) save({ name: name.trim() }, name.trim());
          }}
        >
          <div className="grid gap-2">
            <Label htmlFor={id}>{t("photos.personName")}</Label>
            <Input
              id={id}
              value={name}
              maxLength={80}
              autoFocus
              autoComplete="off"
              onChange={(e) => setName(e.target.value)}
            />
          </div>
          {known.length > 0 && (
            <ul
              aria-label={t("photos.knownPeople")}
              className="grid max-h-[40dvh] grid-cols-3 gap-2 overflow-y-auto p-1"
            >
              {known.map((p) => (
                <li key={p.id}>
                  <button
                    type="button"
                    disabled={add.isPending}
                    className="grid w-full justify-items-center gap-1.5 rounded-xl p-1 text-sm hover:bg-accent"
                    onClick={() => save({ person_id: p.id }, personName(t, p))}
                  >
                    <FaceCrop photoId={p.cover_photo_id} box={p.cover_box} className="size-14" />
                    <span className="max-w-full truncate">{p.name}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
          <DialogFooter>
            <Button type="button" variant="ghost" className="rounded-full" onClick={onClose}>
              {t("photos.cancel")}
            </Button>
            <Button type="submit" className="rounded-full px-6" disabled={add.isPending || !typed}>
              {t("photos.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

/** Where a photo was taken, what it shows and who is in it, in the viewer's drawer. */
export function PhotoInsights({
  photo,
  onPerson,
}: {
  photo: Photo;
  onPerson: (personId: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const details = usePhotoDetails(photo.id).data;
  const { busy, send } = useDocumentAnswer();
  const guest = useIsGuest();
  const updateFace = useUpdateFace();
  const canManage = useCanManagePeople();
  const faces = (details?.faces ?? []).filter((f) => !f.hidden && f.person_id);
  const place = [photo.place_city, photo.place_country].filter(Boolean).join(", ");
  const tags = details?.tags ?? [];
  const names = faces.map((f) => f.person_name).filter((n) => !!n) as string[];
  const facts =
    !photo.caption && details?.simple_description ? photoFacts(photo, names, i18n.language) : null;
  const caption =
    photo.caption ??
    (facts &&
      (!facts.people
        ? facts.when
        : t(facts.when ? "photos.withPeople" : "photos.onlyPeople", facts)));
  const suggest = !!details?.suggest_document && !guest;
  const [adding, setAdding] = useState(false);
  const canAdd = canManage && !!details?.people_by_hand;
  if (
    !place &&
    !caption &&
    !faces.length &&
    !tags.length &&
    !photo.document_kind &&
    !suggest &&
    !canAdd
  )
    return null;
  return (
    <div className="grid gap-3 text-sm">
      {caption && <p>{caption}</p>}
      {suggest && (
        <div className="flex flex-wrap items-center gap-2">
          <span>{t("photos.looksLikeDocument")}</span>
          <Button
            size="sm"
            className="rounded-full"
            disabled={busy}
            onClick={() => send(photo.id, true)}
          >
            {t("photos.sendToInbox")}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            className="rounded-full"
            disabled={busy}
            onClick={() => send(photo.id, false)}
          >
            {t("photos.keepAsPhoto")}
          </Button>
        </div>
      )}
      <div className="flex flex-wrap items-center gap-1.5 text-xs">
        {place && (
          <span className="inline-flex items-center gap-1 rounded-full bg-secondary px-2.5 py-1">
            <MapPin className="size-3" aria-hidden />
            {place}
          </span>
        )}
        {photo.document_kind && (
          <span className="rounded-full bg-secondary px-2.5 py-1">
            {t(`photos.documentKinds.${photo.document_kind}`)}
          </span>
        )}
        {faces.map((f) => (
          <span
            key={f.id}
            data-compact
            className="inline-flex h-(--control-xs) items-center rounded-full bg-secondary hover:bg-accent"
          >
            <button
              type="button"
              className="inline-flex h-full min-w-(--control-xs) items-center gap-1 rounded-full pl-3"
              onClick={() => f.person_id && onPerson(f.person_id)}
            >
              <UserRound className="size-3" aria-hidden />
              {personName(t, { name: f.person_name })}
            </button>
            {canManage && (
              <button
                type="button"
                className="h-full min-w-(--control-xs) rounded-full text-muted-foreground hover:text-foreground"
                aria-label={t("photos.notThisPerson", {
                  name: personName(t, { name: f.person_name }),
                })}
                title={t("photos.notThisPerson", { name: personName(t, { name: f.person_name }) })}
                onClick={() =>
                  updateFace.mutate(
                    { id: f.id, unassign: true },
                    {
                      onSuccess: () =>
                        toast.success(
                          t("photos.faceRemoved", { name: personName(t, { name: f.person_name }) }),
                        ),
                      onError: (e) => toast.error(errorMessage(e, t)),
                    },
                  )
                }
              >
                ×
              </button>
            )}
          </span>
        ))}
        {canAdd && (
          <button
            type="button"
            data-compact
            className="inline-flex h-(--control-xs) items-center gap-1 rounded-full px-3 text-muted-foreground ring-1 ring-border ring-inset hover:bg-accent hover:text-foreground"
            onClick={() => setAdding(true)}
          >
            <UserPlus className="size-3" aria-hidden />
            {t("photos.addPerson")}
          </button>
        )}
        {tags.map((tag) => (
          <span key={tag} className="rounded-full bg-secondary px-2.5 py-1 text-muted-foreground">
            {t(`photoTags.${tag}`, { defaultValue: tag })}
          </span>
        ))}
      </div>
      {canAdd && (
        <AddPersonDialog photoId={adding ? photo.id : null} onClose={() => setAdding(false)} />
      )}
    </div>
  );
}
