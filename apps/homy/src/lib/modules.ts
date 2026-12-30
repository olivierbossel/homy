import type { AppId } from "@homy/core";
import { FolderTree, Inbox, type LucideIcon, Sun } from "lucide-react";
import type { ComponentType } from "react";

/** A place in the navigation. Labels come from i18n `nav.<id>`. */
export interface ModuleDef {
  id: string;
  path: string;
  icon: LucideIcon;
  /**
   * The letter that jumps here after `g` (`g` then `t` opens Today). Unique across modules; empty
   * for an external app, which has none.
   */
  key: string;
  /** Preferred in the mobile dock. */
  dock?: boolean;
}

/**
 * How an app shows what is in several spaces (Family, Mine, shared spaces). Which ones show is
 * the member's selection (`SpaceSelector`, at the top of the sidebar): apps have no space selector
 * of their own.
 * - `merged`: independent items, all in one view, those of other spaces with the space's icon (`SpaceMark`).
 *   The server leaves the other spaces out.
 * - `summed`: totals (a budget, net worth) that add up the selected spaces.
 * - `none`: about people, not spaces (chores between members).
 * An app may mix them per section; its `spaces` then says how its sections do.
 */
export type SpaceMode = "merged" | "summed" | "none";

/** Something new a member can make from anywhere (the command palette). */
export interface CreateCommand {
  /** What the page is asked to open: `?open=<open>` (see `useOpenParam`). */
  open: string;
  /** i18n keys: what it does, and the same action's name on the page when it is another. */
  label: string;
  pageLabel?: string;
  icon: LucideIcon;
  /** The page that does it, when it isn't the app's first one. */
  path?: string;
  /** Only the household's owner and admins may. */
  managers?: boolean;
}

/** What an app brings to the shell. Each app declares one in `src/apps/<id>/manifest.ts`. */
export interface AppManifest extends ModuleDef {
  id: AppId;
  Page: ComponentType;
  /** How the app shows several spaces; per section when it has sections. */
  spaces: SpaceMode | Readonly<Record<string, SpaceMode>>;
  /** Sub-pages at `<path>/<section>`, all shown by `Page`. */
  sections?: readonly string[];
  /** Items have an address of their own, `<path>/<id>`, which `Page` reads. */
  items?: boolean;
  /** Before a section's id, its name's i18n key. */
  sectionLabels?: string;
  /** What a member can add to the app from anywhere. */
  create?: readonly CreateCommand[];
  /** A card on Today. */
  today?: {
    /** i18n key of the card title. */
    title: string;
    Widget: ComponentType;
    /** The large card on the left. */
    primary?: boolean;
  };
  /** A small item in Today's header line. */
  TodayPill?: ComponentType;
  /** The app's household settings, at Household settings → <app>. */
  settings?: ComponentType;
  /**
   * My own preferences for the app, at Settings → <app>. The app's gear links there, and
   * `?open=settings` on its page goes there too.
   */
  preferences?: ComponentType;
}

/** Painted tile background for a module (see `--tile-*` in index.css). */
export const tileStyle = (id: string) => ({
  // An external app (`publisher.name`) has no colors of its own.
  background: `var(--tile-${id.includes(".") ? "external" : id})`,
});

/** Always on, before the apps. */
export const coreModules: ModuleDef[] = [
  { id: "today", path: "/", icon: Sun, key: "t", dock: true },
  { id: "inbox", path: "/inbox", icon: Inbox, key: "i", dock: true },
  { id: "files", path: "/files", icon: FolderTree, key: "f" },
];
