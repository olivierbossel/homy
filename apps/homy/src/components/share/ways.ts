import {
  type AddressBook,
  type Calendar,
  type Contact,
  filesSpaceFolder,
  inFilesArea,
  useCanEditIn,
  useCanManageFamilyBooks,
  useCanManageFamilyCalendars,
  useSpaceOf,
  useSpaces,
} from "@homy/core";
import type { TFunction } from "i18next";
import { Share2 } from "lucide-react";
import type { ItemAction } from "@/components/item-menu";
import { openShare, type Shareable } from "./store";

/** "Share…" in a menu, the same everywhere: menus keep its place, above what deletes. */
export const shareEntry = (t: TFunction, item: Shareable): ItemAction => ({
  label: t("spaces.share"),
  icon: Share2,
  share: true,
  onSelect: () => openShare(item),
});

/** A contact: in Homy, or as a card. Its address book is what goes by link. */
export function useShareContact() {
  const canEdit = useCanEditIn();
  return (contact: Contact, readOnly = false): Shareable => ({
    name: contact.name,
    people: {
      kind: "contact",
      id: contact.id,
      spaceId: contact.space_id,
      fixed: readOnly || !canEdit(contact.space_id),
    },
    contact,
  });
}

/** A file or a folder of Files: in Homy, by link and by email. */
export function useShareFile() {
  const spaces = useSpaces().data;
  return (item: { name: string; path: string; can_edit: boolean }, folder = false): Shareable => {
    const space = inFilesArea(item.path)
      ? spaces?.find((s) => s.folder === filesSpaceFolder(item.path))
      : undefined;
    return {
      name: item.name,
      people: space && { path: item.path, spaceId: space.id, fixed: !item.can_edit },
      link: { path: item.path, name: item.name, folder, editable: item.can_edit },
    };
  };
}

/** Family calendars and address books are the managers'; the others, whoever may edit their space. */
function useCanShareList(manager: boolean) {
  const of = useSpaceOf();
  return (spaceId: string) => {
    const { ownership, space } = of(spaceId);
    return manager || (ownership !== "family" && space?.role === "edit");
  };
}

/** A calendar: in Homy, by link and by email. */
export function useShareCalendar() {
  const canShare = useCanShareList(useCanManageFamilyCalendars());
  return (c: Calendar): Shareable => ({
    name: c.name,
    people: {
      kind: "calendar",
      id: c.id,
      spaceId: c.space_id,
      fixed: !canShare(c.space_id),
      isDefault: c.is_default,
    },
    lists: { app: "calendar", ids: [c.id] },
  });
}

/** An address book: in Homy, by link and by email. */
export function useShareBook() {
  const canShare = useCanShareList(useCanManageFamilyBooks());
  return (b: AddressBook): Shareable => ({
    name: b.name,
    people: {
      kind: "address_book",
      id: b.id,
      spaceId: b.space_id,
      fixed: !canShare(b.space_id),
      isDefault: b.is_default,
    },
    lists: { app: "contacts", ids: [b.id] },
  });
}
