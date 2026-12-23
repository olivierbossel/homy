import type { AppId } from "@homy/core";
import { FolderTree, Inbox, type LucideIcon, Sun } from "lucide-react";
import type { ComponentType } from "react";

/** A place in the navigation. Labels come from i18n `nav.<id>`. */
export interface ModuleDef {
  id: string;
  path: string;
  icon: LucideIcon;
  /** Preferred in the mobile dock. */
  dock?: boolean;
}

/** What an app brings to the shell. Each app declares one in `src/apps/<id>/manifest.ts`. */
export interface AppManifest extends ModuleDef {
  id: AppId;
  Page: ComponentType;
  /** Sub-pages at `<path>/<section>`, all shown by `Page`. */
  sections?: readonly string[];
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
export const tileStyle = (id: string) => ({ background: `var(--tile-${id})` });

/** Always on, before the apps. */
export const coreModules: ModuleDef[] = [
  { id: "today", path: "/", icon: Sun, dock: true },
  { id: "inbox", path: "/inbox", icon: Inbox, dock: true },
  { id: "files", path: "/files", icon: FolderTree },
];
