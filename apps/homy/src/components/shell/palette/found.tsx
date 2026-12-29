import {
  type Found,
  type FoundIn,
  type FoundKind,
  formatDate,
  formatMoney,
  KIND_IN,
  type Recent,
  usePhotoImage,
} from "@homy/core";
import {
  ArrowLeftRight,
  Building2,
  CalendarDays,
  File,
  FileText,
  Folder,
  Images,
  ListChecks,
  type LucideIcon,
  Receipt,
  Repeat,
  ShoppingBasket,
  SquareCheckBig,
  User,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { PhotoPicture } from "@/components/photo-picture";

/** Where the palette sends the member: a page and what to open there. */
export interface Target {
  to: string;
  search?: Record<string, string>;
}

const ICONS: Record<FoundKind, LucideIcon> = {
  contact: User,
  event: CalendarDays,
  photo: Images,
  album: Images,
  person: User,
  document: FileText,
  folder: Folder,
  file: File,
  bill: Receipt,
  transaction: ArrowLeftRight,
  company: Building2,
  subscription: Repeat,
  shopping: ShoppingBasket,
  todo: SquareCheckBig,
  todo_list: SquareCheckBig,
  chore: ListChecks,
};

/** Where an item opens. */
export function targetOf(kind: FoundKind, id: string, found?: Found): Target {
  switch (kind) {
    case "contact":
      return { to: "/contacts", search: { open: id } };
    case "event":
      return {
        to: "/calendar",
        search: { open: id, ...(found?.kind === "event" && { date: found.item.date }) },
      };
    case "photo":
      return { to: "/photos", search: { open: id } };
    case "album":
      return { to: "/photos", search: { album: id } };
    case "person":
      return { to: "/photos", search: { person: id } };
    case "document":
      return { to: "/documents", search: { open: id } };
    case "folder":
      return { to: "/files", search: { path: id } };
    case "file":
      return { to: "/files", search: { reveal: id } };
    case "bill":
      return { to: "/money/bills", search: { open: id } };
    case "transaction":
      return { to: "/money/accounts", search: { open: id } };
    case "company":
      return { to: "/money/companies", search: { open: id } };
    case "subscription":
      return { to: "/money/recurring", search: { open: id } };
    case "shopping":
      return {
        to: "/shopping",
        ...(found?.kind === "shopping" && { search: { open: found.item.list_id } }),
      };
    case "todo":
      return { to: "/todo", search: { open: id } };
    case "todo_list":
      return { to: "/todo", search: { list: id } };
    case "chore":
      return { to: "/chores" };
  }
}

/** The page of an app that lists everything found, when it has a search of its own. */
export function searchPage(app: FoundIn, q: string): Target | null {
  const paths: Partial<Record<FoundIn, string>> = {
    contacts: "/contacts",
    documents: "/documents",
    photos: "/photos",
    money: "/money/accounts",
    files: "/files",
  };
  const to = paths[app];
  return to ? { to, search: { q } } : null;
}

/** Only what has a page of its own is worth going back to. */
export const isRecent = (kind: FoundKind) => kind !== "shopping" && kind !== "chore";

function PhotoThumb({ id, hash }: { id: string; hash?: string | null }) {
  const img = usePhotoImage(id, true);
  return (
    <span className="relative size-8 shrink-0 overflow-hidden rounded-md bg-secondary">
      <PhotoPicture blob={img.data} hash={hash} />
    </span>
  );
}

/** The picture of an item: a photo's or an album's own, else what kind of thing it is. */
export function FoundIcon({ kind, id, found }: { kind: FoundKind; id: string; found?: Found }) {
  const photo = kind === "photo" ? id : found?.kind === "album" ? found.item.cover_id : undefined;
  const hash =
    found?.kind === "photo"
      ? found.item.thumbhash
      : found?.kind === "album"
        ? found.item.cover_thumbhash
        : undefined;
  if (photo) return <PhotoThumb key={photo} id={photo} hash={hash} />;
  const Icon = ICONS[kind];
  return <Icon />;
}

/** A few words that tell an item apart: when, how much, where. */
export function useDetail(): (f: Found) => string {
  const { t, i18n } = useTranslation();
  const lang = i18n.language;
  const day = (d: string | null | undefined) => (d ? formatDate(d, lang) : "");
  const line = (...parts: (string | null | undefined | false)[]) =>
    parts.filter(Boolean).join(" · ");
  return (f) => {
    switch (f.kind) {
      case "contact":
        return line(
          f.item.organization !== f.title && f.item.organization,
          f.item.phones[0]?.value ?? f.item.emails[0]?.value,
        );
      case "event":
        return line(
          formatDate(f.item.date, lang, {
            weekday: "short",
            day: "numeric",
            month: "short",
            year: "numeric",
          }),
          !f.item.all_day &&
            new Date(f.item.starts_at).toLocaleTimeString(lang, {
              hour: "2-digit",
              minute: "2-digit",
            }),
          f.item.location,
        );
      case "photo":
        return line(day(f.item.taken_at), f.item.place_city);
      case "album":
        return line(t("palette.kind.album"), t("photos.count", { count: f.item.photo_count }));
      case "person":
        return t("photos.personPhotos", { count: f.item.photos });
      case "document":
        return day(f.item.doc_date ?? f.item.created_at);
      case "folder":
      case "file":
        return f.item.path.split("/").slice(0, -1).join(" › ");
      case "bill":
        return line(
          t("palette.kind.bill"),
          f.item.amount_minor != null && formatMoney(f.item.amount_minor, f.item.currency, lang),
          f.item.status === "paid" ? t("invoices.paid") : day(f.item.due_date),
        );
      case "transaction":
        return line(formatMoney(f.item.amount_minor, f.item.currency, lang), day(f.item.booked_on));
      case "company":
        return t("palette.kind.company");
      case "subscription":
        return line(
          t("palette.kind.subscription"),
          formatMoney(f.item.amount_minor, f.item.currency, lang),
        );
      case "shopping":
        return line(f.list, f.item.checked && t("palette.kind.bought"));
      case "todo":
        return line(
          f.list,
          f.item.completed_at ? t("palette.kind.completed") : day(f.item.due_date),
          f.item.assignee_name,
        );
      case "todo_list":
        return t("palette.kind.todoList");
      case "chore":
        return f.item.assignee_name ?? "";
    }
  };
}

/** Where a recent or favourite item is, in words. */
export function usePlace(): (r: Recent) => string {
  const { t } = useTranslation();
  return (r) => t(`nav.${KIND_IN[r.kind]}`);
}
