import type { Contact } from "@homy/core";
import type { ReactNode } from "react";
import { create } from "zustand";
import type { ShareKind } from "@/components/spaces";

/** What a link to files, documents or an album opens. `editable`: the member may change it, so they
 * may let visitors do it (for an album, add photos). */
export type LinkedItem = { name: string } & (
  | { path: string; folder: boolean; editable: boolean }
  | { documentId: string; editable: boolean }
  | { folderId: string; editable: boolean }
  | { albumId: string; editable: boolean }
);

/** A to-do list to share by link. `editable`: the member may let visitors complete and add tasks. */
export interface LinkedTodo {
  id: string;
  name: string;
  editable: boolean;
}

/** The kinds of links, as the server names them. */
export type LinkKind = "files" | "contacts" | "calendar" | "todo";

/** A link, whatever it opens, as the lists of links and the email show it. */
export interface AnyLink {
  id: string;
  name: string;
  token: string;
  url?: string | null;
  status: string;
  expires_at?: string | null;
  has_password: boolean;
  allow_download: boolean;
  allow_edit: boolean;
  views: number;
  mine: boolean;
  created_by_name: string;
  created_at: string;
}

/** An item of a space, or a file or folder by its path in Files. */
export type SharedWith = ({ kind: ShareKind; id: string } | { path: string }) & {
  spaceId: string;
  /** The member sees who it is shared with, but can't change it. */
  fixed?: boolean;
  /** The default calendar or address book of its space, which gets a new one when it goes. */
  isDefault?: boolean;
};

/**
 * Something to share. Each field is one way of sharing it: give those the item supports, and the
 * window shows them. A new way of sharing is a field here and its panel in `window.tsx`.
 */
export interface Shareable {
  name: string;
  /** The window's title, when it isn't about one item ("Share calendars"). */
  title?: string;
  /** In Homy: who sees it. */
  people?: SharedWith;
  /** By link: a file, a folder, a document or an album. */
  link?: LinkedItem;
  /** By link: a to-do list. */
  todo?: LinkedTodo;
  /** By link: address books or calendars, those picked first. */
  lists?: { app: "contacts" | "calendar"; ids: string[] };
  /** By email: this link and no other. */
  send?: { kind: LinkKind; link: AnyLink };
  /** Change a link and nothing else: its form, which calls `done` once saved or left. */
  edit?: (done: () => void) => ReactNode;
  /** As a contact card: a QR code or a file. */
  contact?: Contact;
}

export const useSharing = create<{ item: Shareable | null }>(() => ({ item: null }));

/** Open the Share window, over whatever is on screen. */
export const openShare = (item: Shareable) => useSharing.setState({ item });
