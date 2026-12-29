import {
  type FilesShareLink,
  inFilesArea,
  parentFilesPath,
  shareUrl,
  useAppEnabled,
  useFilesShareOps,
  useFilesShares,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import { FileText, FolderOpen, Images } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { useCalendarLinks } from "@/apps/calendar/links";
import { useBookLinks } from "@/apps/contacts/links";
import { useTodoLinks } from "@/apps/todo/links";
import type { ItemAction } from "@/components/item-menu";
import { useLinkOrigin } from "./fields";
import type { ItemKind } from "./kinds";
import { EditFileLink } from "./link";
import type { AnyLink, LinkKind } from "./store";

/** A link of any kind, with what the page of shared things needs to show and change it. */
export interface SharedLink {
  kind: LinkKind;
  /** What it opens. */
  type: ItemKind;
  link: AnyLink;
  address: string;
  /** What to say of it: first where it leads, then its own options. */
  about: (string | false | null | undefined)[];
  /** Where that is in Homy, when the member can go there. */
  place?: ItemAction | null | false;
  edit: (done: () => void) => ReactNode;
  stop: () => Promise<unknown>;
  forget: () => Promise<unknown>;
  decide: (id: string, approve: boolean) => Promise<unknown>;
}

const typeOf = (l: FilesShareLink): ItemKind =>
  l.album_id
    ? "album"
    : l.document_id
      ? "document"
      : l.folder_id
        ? "folder"
        : l.folder
          ? "files_folder"
          : "file";

/** Links to files, folders, documents and albums. */
function useFileLinks(everyone: boolean): SharedLink[] | undefined {
  const { t } = useTranslation();
  const query = useFilesShares({ all: everyone });
  const ops = useFilesShareOps();
  const origin = useLinkOrigin();
  const navigate = useNavigate();
  const photosOn = useAppEnabled("photos");
  const documentsOn = useAppEnabled("documents");

  const placeOf = (l: FilesShareLink): SharedLink["place"] => {
    if (l.status === "gone" || !(l.mine || l.path)) return null;
    if (l.album_id) {
      const to = `/photos/${l.album_id}`;
      return (
        photosOn && {
          label: t("shares.showInPhotos"),
          icon: Images,
          onSelect: () => void navigate({ to }),
        }
      );
    }
    if (l.document_id || l.folder_id) {
      const search = l.document_id ? { open: l.document_id } : { folder: l.folder_id };
      return (
        documentsOn && {
          label: t("shares.showInDocuments"),
          icon: FileText,
          onSelect: () => void navigate({ to: "/documents", search }),
        }
      );
    }
    const path = l.path;
    if (!path || !inFilesArea(path)) return null;
    return {
      label: t("shares.show"),
      icon: FolderOpen,
      onSelect: () =>
        void navigate({ to: "/files", search: { path: l.folder ? path : parentFilesPath(path) } }),
    };
  };

  if (query.isLoading) return undefined;
  return (query.data ?? []).map((link) => ({
    kind: "files",
    type: typeOf(link),
    link,
    address: shareUrl(link, origin),
    about: [
      link.path && inFilesArea(link.path)
        ? link.path
        : link.name !== link.item_name && link.item_name,
      link.allow_uploads && t("shares.takesPhotos"),
      link.strip_location && t("shares.withoutLocation"),
    ],
    place: placeOf(link),
    edit: (done) => <EditFileLink link={link} onDone={done} />,
    stop: () => ops.revoke(link.id),
    forget: () => ops.forget(link.id),
    decide: ops.decide,
  }));
}

/**
 * The links the member made (`everyone`: the household's), of every kind, the newest first;
 * `undefined` while they load. A new kind of link doesn't compile until it has its line here.
 */
export function useSharedLinks(everyone: boolean): SharedLink[] | undefined {
  const byKind: Record<LinkKind, SharedLink[] | undefined> = {
    files: useFileLinks(everyone),
    contacts: useBookLinks(everyone),
    calendar: useCalendarLinks(everyone),
    todo: useTodoLinks(everyone),
  };
  const all: SharedLink[] = [];
  for (const links of Object.values(byKind)) {
    if (!links) return undefined;
    all.push(...links);
  }
  return all.sort((a, b) => b.link.created_at.localeCompare(a.link.created_at));
}
