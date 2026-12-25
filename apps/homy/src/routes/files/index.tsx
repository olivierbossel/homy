import {
  type FilesFile,
  type FilesItem,
  fileExtension,
  formatBytes,
  parentFilesPath,
  splitFilesPath,
  useAppEnabled,
  useCurrentHousehold,
  useFilesDownload,
  useFilesFavorites,
  useFilesRecents,
  useFilesSearch,
  useFilesTouch,
} from "@homy/core";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  CheckSquare,
  ClipboardPaste,
  Columns2,
  Copy,
  Download,
  Expand,
  FileArchive,
  FileText,
  FolderInput,
  FolderOpen,
  FolderPlus,
  FolderTree,
  FolderUp,
  HardDrive,
  Image as ImageIcon,
  Info,
  Keyboard,
  Link2,
  PanelRight,
  Pencil,
  Rows2,
  Scissors,
  Search,
  Shrink,
  Square,
  Star,
  StarOff,
  Trash2,
  Upload,
} from "lucide-react";
import { type DragEvent, useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { CompressDialog } from "@/apps/photos/compression";
import type { ItemActions } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { cn } from "@/lib/utils";
import { FoundView } from "./found";
import { InfoPanel } from "./info";
import { ItemVisual } from "./items";
import { MountDialog } from "./mount";
import { NavTree } from "./nav-tree";
import { DRAG_TYPE, droppedFiles, inFilesArea, pickedFiles, spaceOf, useFileActions } from "./ops";
import { type PaneKey, PaneView } from "./pane";
import { QuickLook } from "./quick-look";
import { saveBlob } from "./save";
import { ShareDialog } from "./share";
import { ShortcutsDialog } from "./shortcuts";
import {
  type FilesView,
  type IconSize,
  type Pane,
  type SplitMode,
  useLocalPref,
  usePane,
} from "./state";
import { TrashView } from "./trash";

export interface FilesSearch {
  path?: string;
  path2?: string;
  view?: FilesView;
  view2?: FilesView;
  split?: SplitMode;
  /** The Trash instead of the panes. */
  trash?: boolean;
  /** Recently opened files instead of the panes. */
  recent?: boolean;
  /** Search results instead of the panes: words, a folder to search in, a type. */
  q?: string;
  within?: string;
  type?: string;
}

const VIEWS = ["list", "icons", "columns"] as const;
const TYPES = [
  "folder",
  "image",
  "video",
  "audio",
  "pdf",
  "text",
  "spreadsheet",
  "archive",
  "other",
] as const;
const yes = (v: unknown) => v === true || v === 1 || v === "1" || v === "true";

/** Read `/files` search params, dropping anything unknown. */
export function filesSearch(s: Record<string, unknown>): FilesSearch {
  const str = (v: unknown) => (typeof v === "string" && v ? v : undefined);
  const view = (v: unknown) => (VIEWS.includes(v as FilesView) ? (v as FilesView) : undefined);
  return {
    path: str(s.path),
    path2: str(s.path2),
    view: view(s.view),
    view2: view(s.view2),
    split: s.split === "side" || s.split === "stack" ? s.split : undefined,
    trash: yes(s.trash) ? true : undefined,
    recent: yes(s.recent) ? true : undefined,
    q: str(s.q),
    within: str(s.within),
    type: TYPES.includes(s.type as (typeof TYPES)[number]) ? (s.type as string) : undefined,
  };
}

function useIsDesktop() {
  const query = "(min-width: 1024px)";
  const [desktop, setDesktop] = useState(() => window.matchMedia(query).matches);
  useEffect(() => {
    const m = window.matchMedia(query);
    const on = () => setDesktop(m.matches);
    m.addEventListener("change", on);
    return () => m.removeEventListener("change", on);
  }, []);
  return desktop;
}

/** What a member may do to an item, as the server will allow it. */
const renamable = (i: FilesItem) =>
  i.can_edit &&
  (i.type === "folder"
    ? i.kind === "folder" || i.kind === "album"
    : i.kind === "file" || i.kind === "document");
const deletable = (i: FilesItem) =>
  i.can_edit &&
  (i.type === "folder" ? ["folder", "album", "date"].includes(i.kind) : i.kind !== "inbox");
const movable = (i: FilesItem) =>
  i.can_edit && (i.type === "file" || i.kind === "folder" || i.kind === "album");
/** Files and the folders members make (Files and Documents folders, albums) can be shared by
 * link; spaces, apps and months can't. */
const shareable = (i: FilesItem) => i.type === "file" || i.kind === "folder" || i.kind === "album";
const isZip = (i: FilesItem) =>
  i.type === "file" && i.kind === "file" && fileExtension(i.name) === "zip";

/**
 * The household's files as a file manager: Photos, Documents, the Files area and the Inbox by
 * space, in list, icon or column view, in one or two panes, with an info panel, Quick Look,
 * copy/cut/paste, drag and drop, uploads and a Trash.
 */
export function FilesPage() {
  const { t, i18n } = useTranslation();
  const search = useSearch({ strict: false }) as FilesSearch;
  const navigate = useNavigate();
  const desktop = useIsDesktop();
  const split = desktop ? search.split : undefined;
  const setSearch = useCallback(
    (patch: Partial<FilesSearch>) =>
      void navigate({
        to: "/files",
        search: (prev: FilesSearch) => {
          const next = { ...prev, ...patch };
          // Empty values stay out of the URL.
          for (const k of Object.keys(next) as (keyof FilesSearch)[]) {
            if (!next[k]) delete next[k];
          }
          return next;
        },
        replace: true,
      }),
    [navigate],
  );

  const p1 = usePane(
    "1",
    search.path ?? "",
    useCallback((p: string) => setSearch({ path: p }), [setSearch]),
    search.view,
    (v) => setSearch({ view: v }),
  );
  const p2 = usePane(
    "2",
    search.path2 ?? "",
    useCallback((p: string) => setSearch({ path2: p }), [setSearch]),
    search.view2,
    (v) => setSearch({ view2: v }),
    !!split,
  );
  const [focusedId, setFocusedId] = useState<"1" | "2">("1");
  const focusedPane = split && focusedId === "2" ? p2 : p1;

  const [iconSize, setIconSize] = useLocalPref<IconSize>("iconSize", "medium", [
    "small",
    "medium",
    "large",
  ]);
  const [infoPref, setInfoPref] = useLocalPref("info", "on", ["on", "off"]);
  const [infoSheet, setInfoSheet] = useState(false);
  const [foldersSheet, setFoldersSheet] = useState(false);
  const [shortcuts, setShortcuts] = useState(false);
  const [mounting, setMounting] = useState(false);
  const [selecting, setSelecting] = useState(false);
  const [zipping, setZipping] = useState(false);
  const [look, setLook] = useState<{ pane: "1" | "2" | "found"; index: number } | null>(null);
  const [compressing, setCompressing] = useState<{ id: string; name: string } | null>(null);
  const [sharing, setSharing] = useState<{ path: string; name: string } | null>(null);
  const download = useFilesDownload();
  const touch = useFilesTouch();
  const favorites = useFilesFavorites();
  // What replaces the panes: the Trash, Recents or search results.
  const mode = search.trash ? "trash" : search.recent ? "recent" : search.q ? "search" : null;
  const found = useFilesSearch(
    mode === "search" ? (search.q ?? "") : "",
    search.within,
    search.type,
  );
  const recents = useFilesRecents(mode === "recent");
  const foundItems: FilesItem[] =
    mode === "search"
      ? [
          ...(found.data?.folders ?? []).map((f) => ({ type: "folder" as const, ...f })),
          ...(found.data?.files ?? []).map((f) => ({ type: "file" as const, ...f })),
        ]
      : mode === "recent"
        ? (recents.data ?? []).map((f) => ({ type: "file" as const, ...f }))
        : [];
  const leave = {
    trash: undefined,
    recent: undefined,
    q: undefined,
    within: undefined,
    type: undefined,
  };
  const searchBox = useRef<HTMLInputElement>(null);
  const [text, setText] = useState(search.q ?? "");
  // Typing searches after a pause; an empty box closes the results.
  useEffect(() => {
    const q = text.trim();
    if (q === (search.q ?? "")) return;
    const id = setTimeout(
      () => setSearch(q ? { q, trash: undefined, recent: undefined } : { q: undefined }),
      250,
    );
    return () => clearTimeout(id);
  }, [text, search.q, setSearch]);
  // Closed from elsewhere: the box empties too.
  useEffect(() => {
    if (!search.q) setText("");
  }, [search.q]);
  const role = useCurrentHousehold()?.role;
  const manager = role === "owner" || role === "admin";
  const photosOn = useAppEnabled("photos");
  const docsOn = useAppEnabled("documents");
  const actions = useFileActions((paths) => {
    // Land on what was made or moved, when it is in the pane's folder.
    const here = paths.filter((p) => parentFilesPath(p) === focusedPane.path);
    if (here.length) focusedPane.setSelected(here);
  });
  const filesInput = useRef<HTMLInputElement>(null);
  const folderInput = useRef<HTMLInputElement>(null);
  const [uploadTo, setUploadTo] = useState("");
  const pickUpload = (folder: string, whole: boolean) => {
    setUploadTo(folder);
    (whole ? folderInput : filesInput).current?.click();
  };

  const size = (n: number) => formatBytes(n, i18n.language);
  const dateFormat = new Intl.DateTimeFormat(i18n.language, {
    dateStyle: "medium",
    timeStyle: "short",
  });
  const date = (iso: string) => dateFormat.format(new Date(iso));
  const toggleInfo = () => {
    if (desktop) setInfoPref(infoPref === "on" ? "off" : "on");
    else setInfoSheet((o) => !o);
  };
  const showInfo = () => {
    if (desktop) setInfoPref("on");
    else setInfoSheet(true);
  };

  // `?` shows the shortcuts and `/` goes to search, anywhere on the page (not while typing).
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement;
      if (el.closest("input, textarea, [contenteditable=true]")) return;
      if (e.key === "?") {
        e.preventDefault();
        setShortcuts(true);
      } else if (e.key === "/" && !e.metaKey && !e.ctrlKey) {
        e.preventDefault();
        searchBox.current?.focus();
      }
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
  }, []);

  const filesOf = (p: Pane) =>
    p.items.filter((i): i is FilesItem & { type: "file" } => i.type === "file");
  const lookable = (id: "1" | "2" | "found") =>
    id === "found"
      ? foundItems.filter((i): i is FilesItem & { type: "file" } => i.type === "file")
      : filesOf(id === "1" ? p1 : p2);
  const quickLook = (id: "1" | "2" | "found", item: FilesItem) => {
    if (item.type !== "file") return;
    const index = lookable(id).findIndex((f) => f.path === item.path);
    if (index < 0) return;
    setLook({ pane: id, index });
    touch(item.path);
  };
  /** Back to the panes, on the folder of `path` with it selected. */
  const reveal = (path: string) => {
    setSearch(leave);
    focusedPane.reveal(path);
  };
  const shareAction = (item: FilesItem) =>
    shareable(item) && {
      label: t("shares.action"),
      icon: Link2,
      onSelect: () => setSharing({ path: item.path, name: item.name }),
    };
  const favoriteOf = (path: string) => favorites.data?.find((f) => f.path === path);
  const favoriteAction = (path: string) => {
    const fav = favoriteOf(path);
    return fav
      ? {
          label: t("files.unfavorite"),
          icon: StarOff,
          onSelect: () => void favorites.remove(fav.id),
        }
      : {
          label: t("files.favorite"),
          icon: Star,
          onSelect: () =>
            void favorites.add(path).catch(() => toast.error(t("files.favoriteFailed"))),
        };
  };
  const open = (id: "1" | "2") => (item: FilesItem) => {
    if (item.type === "folder") (id === "1" ? p1 : p2).go(item.path);
    else quickLook(id, item);
  };
  const openInOther = (id: "1" | "2", path: string) => {
    if (id === "1") {
      setSearch({ split: split ?? "side", path2: path });
      setFocusedId("2");
    } else {
      setSearch({ path });
      setFocusedId("1");
    }
  };

  const zipOf = async (make: () => Promise<Blob>, name: string) => {
    setZipping(true);
    try {
      saveBlob(await make(), `${name}.zip`);
    } catch {
      toast.error(t("files.zipFailed"));
    } finally {
      setZipping(false);
    }
  };
  const saveFile = async (f: FilesFile) => {
    try {
      saveBlob(await download.file(f.id), f.name);
      touch(f.path);
    } catch {
      toast.error(t("files.unreadable"));
    }
  };
  const downloadItems = (items: FilesItem[], folderName: string) => {
    const [only] = items;
    if (items.length === 1 && only?.type === "file") return void saveFile(only);
    if (items.length === 1 && only) {
      return void zipOf(() => download.zip(only.path), only.name);
    }
    void zipOf(() => download.zipSelection(items.map((i) => i.path)), folderName);
  };

  /** A folder's actions: the pane background, a breadcrumb segment. */
  const folderActions =
    (id: "1" | "2") =>
    (path: string, name: string): ItemActions => {
      const pane = id === "1" ? p1 : p2;
      // Only the folder on screen says whether it takes new things.
      const writable = path === pane.path && !!pane.tree.data?.can_edit;
      return [
        { label: t("itemMenu.open"), icon: Expand, onSelect: () => pane.go(path) },
        desktop && {
          label: t("files.otherPane"),
          icon: Columns2,
          onSelect: () => openInOther(id, path),
        },
        writable && {
          label: t("files.newFolder"),
          icon: FolderPlus,
          separated: true,
          onSelect: () => void actions.newFolder(path),
        },
        writable && {
          label: actions.clipboard
            ? t("files.pasteCount", { count: actions.clipboard.paths.length })
            : t("files.paste"),
          icon: ClipboardPaste,
          disabled: !actions.clipboard || actions.busy,
          onSelect: () => void actions.paste(path),
        },
        writable && {
          label: t("files.uploadFiles"),
          icon: Upload,
          onSelect: () => pickUpload(path, false),
        },
        writable && {
          label: t("files.uploadFolder"),
          icon: FolderUp,
          onSelect: () => pickUpload(path, true),
        },
        {
          label: path ? t("files.downloadFolder") : t("files.downloadAll"),
          icon: Download,
          disabled: zipping,
          onSelect: () => void zipOf(() => download.zip(path), path ? name : "Homy"),
        },
        !!path && favoriteAction(path),
        { label: t("files.getInfo"), icon: Info, onSelect: showInfo, separated: true },
      ];
    };

  /** Cut, copy, compress and delete, for an item or the selection. */
  const editActions = (id: "1" | "2", items: FilesItem[]): ItemActions => {
    const pane = id === "1" ? p1 : p2;
    const paths = items.map((i) => i.path);
    const first = items[0];
    const zipTo =
      pane.tree.data?.can_edit && inFilesArea(pane.path)
        ? pane.path
        : first
          ? `${spaceOf(first.path)}/Files`
          : "";
    return [
      items.every(movable) && {
        label: t("files.cut"),
        icon: Scissors,
        separated: true,
        onSelect: () => actions.cut(paths),
      },
      {
        label: t("files.copy"),
        icon: Copy,
        separated: !items.every(movable),
        onSelect: () => actions.copy(paths),
      },
      desktop &&
        split &&
        items.every(movable) && {
          label: t("files.moveToOther"),
          icon: FolderInput,
          onSelect: () => void actions.transfer(paths, (id === "1" ? p2 : p1).path, false),
        },
      items.length === 1 &&
        first &&
        renamable(first) && {
          label: t("itemMenu.rename"),
          icon: Pencil,
          onSelect: () => void actions.rename(first.path),
        },
      !!zipTo && {
        label: t("files.compressZip"),
        icon: FileArchive,
        disabled: actions.busy,
        onSelect: () => void actions.compress(paths, zipTo),
      },
      items.length === 1 &&
        first &&
        isZip(first) &&
        first.can_edit && {
          label: t("files.extract"),
          icon: FolderInput,
          disabled: actions.busy,
          onSelect: () => void actions.extract(first.path),
        },
      items.every(deletable) && {
        label: t("files.moveToTrash"),
        icon: Trash2,
        destructive: true,
        separated: true,
        onSelect: () => void actions.trash(paths),
      },
    ];
  };

  /** An item's context menu; for the whole selection when the item is part of it. */
  const actionsFor =
    (id: "1" | "2") =>
    (item: FilesItem): ItemActions => {
      const pane = id === "1" ? p1 : p2;
      const many = pane.selected.length > 1 && pane.selected.includes(item.path);
      if (many) {
        return [
          {
            label: t("files.downloadSelection", { count: pane.selection.length }),
            icon: Download,
            disabled: zipping,
            onSelect: () =>
              downloadItems(pane.selection, splitFilesPath(pane.path).at(-1) ?? "Homy"),
          },
          ...editActions(id, pane.selection),
          { label: t("files.getInfo"), icon: Info, onSelect: showInfo, separated: true },
        ];
      }
      if (item.type === "folder") {
        return [
          { label: t("itemMenu.open"), icon: Expand, onSelect: () => pane.go(item.path) },
          desktop && {
            label: t("files.otherPane"),
            icon: Columns2,
            onSelect: () => openInOther(id, item.path),
          },
          item.files > 0 && {
            label: t("files.downloadFolder"),
            icon: Download,
            disabled: zipping,
            onSelect: () => void zipOf(() => download.zip(item.path), item.name),
          },
          favoriteAction(item.path),
          shareAction(item),
          item.can_edit &&
            !!actions.clipboard &&
            item.kind !== "space" &&
            item.kind !== "spaces" &&
            !item.path.endsWith("/Inbox") && {
              label: t("files.pasteInto", { count: actions.clipboard.paths.length }),
              icon: ClipboardPaste,
              disabled: actions.busy,
              onSelect: () => void actions.paste(item.path),
            },
          ...editActions(id, [item]),
          { label: t("files.getInfo"), icon: Info, onSelect: showInfo, separated: true },
        ];
      }
      return [
        { label: t("itemMenu.open"), icon: Expand, onSelect: () => quickLook(id, item) },
        { label: t("files.download"), icon: Download, onSelect: () => void saveFile(item) },
        favoriteAction(item.path),
        shareAction(item),
        item.kind === "photo" &&
          photosOn && {
            label: t("itemMenu.showInPhotos"),
            icon: ImageIcon,
            onSelect: () => void navigate({ to: "/photos", search: { open: item.item_id } }),
          },
        item.kind === "document" &&
          docsOn && {
            label: t("files.openInDocuments"),
            icon: FileText,
            onSelect: () => void navigate({ to: "/documents", search: { open: item.item_id } }),
          },
        item.kind === "photo" &&
          photosOn &&
          manager &&
          item.can_edit && {
            label: t("itemMenu.compress"),
            icon: Shrink,
            onSelect: () => setCompressing({ id: item.item_id, name: item.name }),
          },
        ...editActions(id, [item]),
        { label: t("files.getInfo"), icon: Info, onSelect: showInfo, separated: true },
      ];
    };

  /** The "…" menu of a pane's bar: for the selection, else the folder. */
  const selectionActions = (id: "1" | "2"): ItemActions => {
    const pane = id === "1" ? p1 : p2;
    const [first] = pane.selection;
    if (pane.selection.length === 1 && first) return actionsFor(id)(first);
    if (pane.selection.length > 1 && first) return actionsFor(id)(first);
    return folderActions(id)(pane.path, splitFilesPath(pane.path).at(-1) ?? t("nav.files"));
  };

  /** A search result or a recent file: open it, show it in its folder, and what files do. */
  const foundActions = (item: FilesItem): ItemActions => [
    {
      label: t("itemMenu.open"),
      icon: Expand,
      onSelect: () => openFound(item),
    },
    item.type === "file" && {
      label: t("files.showInFolder"),
      icon: FolderOpen,
      onSelect: () => reveal(item.path),
    },
    item.type === "file"
      ? { label: t("files.download"), icon: Download, onSelect: () => void saveFile(item) }
      : {
          label: t("files.downloadFolder"),
          icon: Download,
          disabled: zipping,
          onSelect: () => void zipOf(() => download.zip(item.path), item.name),
        },
    favoriteAction(item.path),
    shareAction(item),
    ...editActions(focusedId, [item]),
  ];
  const openFound = (item: FilesItem) => {
    if (item.type === "file") return quickLook("found", item);
    setSearch(leave);
    focusedPane.go(item.path);
  };
  const searchFilters = mode === "search" && (
    <>
      <Select
        value={search.within ?? "all"}
        onValueChange={(v) => setSearch({ within: v === "all" ? undefined : v })}
      >
        <SelectTrigger size="sm" className="w-auto max-w-56" aria-label={t("files.searchIn")}>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="all">{t("files.searchEverywhere")}</SelectItem>
          {(search.within || focusedPane.path) && (
            <SelectItem value={search.within || focusedPane.path}>
              {t("files.searchFolder", {
                name: splitFilesPath(search.within || focusedPane.path).at(-1),
              })}
            </SelectItem>
          )}
        </SelectContent>
      </Select>
      <Select
        value={search.type ?? "all"}
        onValueChange={(v) => setSearch({ type: v === "all" ? undefined : v })}
      >
        <SelectTrigger size="sm" className="w-auto" aria-label={t("files.searchType")}>
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="all">{t("files.anyType")}</SelectItem>
          {TYPES.map((k) => (
            <SelectItem key={k} value={k}>
              {k === "folder" ? t("files.kind_folder") : t(`files.type_${k}`)}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </>
  );

  const lookFiles = look ? lookable(look.pane) : [];
  const folderName = (p: Pane) => splitFilesPath(p.path).at(-1) ?? t("nav.files");
  const info = (
    <InfoPanel
      selection={focusedPane.selection}
      folder={focusedPane.tree.data}
      folderName={folderName(focusedPane)}
      size={size}
      date={date}
    />
  );
  const summary = focusedPane.tree.data;
  const selectedCount = focusedPane.selected.length;

  /** Keys of a pane that change files (Cmd-C, Cmd-X, Cmd-V, F2, Delete…). */
  const onKey = (id: "1" | "2") => (key: PaneKey) => {
    const pane = id === "1" ? p1 : p2;
    const items = pane.selection;
    const paths = items.map((i) => i.path);
    const writable = !!pane.tree.data?.can_edit;
    switch (key) {
      case "copy":
        if (paths.length) actions.copy(paths);
        return;
      case "cut":
        if (paths.length && items.every(movable)) actions.cut(paths);
        return;
      case "paste":
        if (writable) void actions.paste(pane.path);
        return;
      case "rename": {
        const [one] = items;
        if (items.length === 1 && one && renamable(one)) void actions.rename(one.path);
        return;
      }
      case "delete":
        if (paths.length && items.every(deletable)) void actions.trash(paths);
        return;
      case "newFolder":
        if (writable) void actions.newFolder(pane.path);
        return;
      case "undo":
        void actions.undo();
        return;
    }
  };

  /** Something dropped on a folder: Files items (moved, or copied with Alt), or files from the
   * computer (uploaded). */
  const dropInto = (target: string) => (e: DragEvent) => {
    e.preventDefault();
    const copy = e.altKey;
    const internal = e.dataTransfer.getData(DRAG_TYPE);
    if (internal) {
      const paths = (JSON.parse(internal) as string[]).filter(
        (p) => p !== target && (copy || parentFilesPath(p) !== target),
      );
      if (paths.length) void actions.transfer(paths, target, copy);
      return;
    }
    if (e.dataTransfer.types.includes("Files")) {
      void droppedFiles(e.dataTransfer).then((files) => actions.upload(target, files));
    }
  };

  const paneProps = (id: "1" | "2", pane: Pane, label: string) => {
    const [only] = pane.selection;
    return {
      onKey: onKey(id),
      dropInto,
      cutPaths: actions.clipboard?.mode === "cut" ? actions.clipboard.paths : [],
      pane,
      paneId: id,
      label,
      focused: !!split && focusedId === id,
      onFocus: () => setFocusedId(id),
      iconSize,
      setIconSize,
      selecting,
      onOpen: open(id),
      onQuickLook: (item: FilesItem) => quickLook(id, item),
      onToggleInfo: toggleInfo,
      actionsFor: actionsFor(id),
      folderActions: folderActions(id),
      selectionActions: selectionActions(id),
      size,
      date,
      // Columns end with the selected file, as in a file manager.
      preview:
        pane.view === "columns" && pane.selection.length === 1 && only?.type === "file" ? (
          <ColumnPreview item={only} size={size} date={date} />
        ) : null,
    };
  };

  return (
    <div className="grid gap-4" data-page-shortcuts>
      <header className="flex flex-wrap items-end justify-between gap-4 px-2 pt-4 pb-1 lg:pt-10">
        <div className="min-w-0">
          <h1 className="text-4xl font-light tracking-tight">{t("nav.files")}</h1>
          <p className="mt-1 text-sm text-muted-foreground tabular-nums" aria-live="polite">
            {selectedCount > 0
              ? t("files.selected", { count: selectedCount })
              : summary
                ? t("files.summary", {
                    count: summary.total_files,
                    size: size(summary.total_bytes),
                  })
                : "\u00a0"}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          <div className="relative w-full sm:w-64">
            <Search
              className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground"
              aria-hidden
            />
            <Input
              ref={searchBox}
              type="search"
              value={text}
              onChange={(e) => setText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Escape") {
                  setText("");
                  setSearch({ q: undefined, within: undefined, type: undefined });
                  e.currentTarget.blur();
                }
              }}
              placeholder={t("files.searchPlaceholder")}
              aria-label={t("files.search")}
              className="pl-8"
            />
          </div>
          <Button variant="outline" className="lg:hidden" onClick={() => setFoldersSheet(true)}>
            <FolderTree />
            {t("files.folders")}
          </Button>
          <Button
            variant={selecting ? "secondary" : "outline"}
            onClick={() => {
              setSelecting(!selecting);
              if (selecting) focusedPane.clear();
            }}
            aria-pressed={selecting}
          >
            {selecting ? <CheckSquare /> : <Square />}
            {selecting ? t("files.doneSelecting") : t("files.select")}
          </Button>
          {!mode && summary?.can_edit && (
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button variant="outline" disabled={actions.busy}>
                  <Upload />
                  {t("files.upload")}
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem onSelect={() => pickUpload(focusedPane.path, false)}>
                  <Upload />
                  {t("files.uploadFiles")}
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => pickUpload(focusedPane.path, true)}>
                  <FolderUp />
                  {t("files.uploadFolder")}
                </DropdownMenuItem>
                <DropdownMenuItem onSelect={() => void actions.newFolder(focusedPane.path)}>
                  <FolderPlus />
                  {t("files.newFolder")}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          )}
          {!mode && summary && summary.total_files > 0 && (
            <Button
              variant="outline"
              disabled={zipping}
              onClick={() =>
                selectedCount
                  ? downloadItems(focusedPane.selection, folderName(focusedPane))
                  : void zipOf(
                      () => download.zip(focusedPane.path),
                      focusedPane.path ? folderName(focusedPane) : "Homy",
                    )
              }
            >
              <Download />
              {zipping
                ? t("files.zipping")
                : selectedCount
                  ? t("files.downloadSelection", { count: selectedCount })
                  : focusedPane.path
                    ? t("files.downloadFolder")
                    : t("files.downloadAll")}
            </Button>
          )}
          {desktop && (
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button variant="outline" size="icon" aria-label={t("files.split")}>
                  {split === "stack" ? <Rows2 /> : <Columns2 />}
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuRadioGroup
                  value={split ?? "off"}
                  onValueChange={(v) => {
                    setSearch({ split: v === "off" ? undefined : (v as SplitMode) });
                    if (v === "off") setFocusedId("1");
                  }}
                >
                  <DropdownMenuRadioItem value="off">{t("files.splitOff")}</DropdownMenuRadioItem>
                  <DropdownMenuRadioItem value="side">{t("files.splitSide")}</DropdownMenuRadioItem>
                  <DropdownMenuRadioItem value="stack">
                    {t("files.splitStack")}
                  </DropdownMenuRadioItem>
                </DropdownMenuRadioGroup>
              </DropdownMenuContent>
            </DropdownMenu>
          )}
          <Button
            variant={desktop && infoPref === "on" ? "secondary" : "outline"}
            size="icon"
            onClick={toggleInfo}
            aria-label={t("files.toggleInfo")}
            aria-pressed={desktop ? infoPref === "on" : infoSheet}
          >
            <PanelRight />
          </Button>
          {desktop && (
            <Button
              variant="outline"
              size="icon"
              onClick={() => setMounting(true)}
              aria-label={t("mount.title")}
              title={t("mount.title")}
            >
              <HardDrive />
            </Button>
          )}
          {desktop && (
            <Button
              variant="outline"
              size="icon"
              onClick={() => setShortcuts(true)}
              aria-label={t("files.shortcuts")}
            >
              <Keyboard />
            </Button>
          )}
        </div>
      </header>

      <div className="flex gap-4 lg:h-[calc(100dvh-14rem)] lg:min-h-[28rem]">
        <aside className="panel hidden w-60 shrink-0 overflow-y-auto p-2 lg:block">
          <NavTree
            current={mode ? null : focusedPane.path}
            onGo={(p) => {
              if (mode) setSearch(leave);
              focusedPane.go(p);
            }}
            onReveal={reveal}
            onTrash={() => setSearch({ ...leave, trash: true })}
            trashOpen={mode === "trash"}
            onRecent={() => setSearch({ ...leave, recent: true })}
            recentOpen={mode === "recent"}
            dropInto={dropInto}
          />
        </aside>
        {mode === "trash" ? (
          <TrashView size={size} date={date} onClose={() => setSearch(leave)} />
        ) : mode ? (
          <FoundView
            kind={mode}
            title={mode === "recent" ? t("files.recents") : t("files.resultsFor", { q: search.q })}
            items={foundItems}
            byContent={mode === "search" ? found.data?.by_content : []}
            loading={mode === "search" ? found.isPending : recents.isPending}
            empty={mode === "recent" ? t("files.recentsEmpty") : t("files.noResults")}
            filters={searchFilters}
            onOpen={openFound}
            actionsFor={foundActions}
            onClose={() => setSearch(leave)}
            size={size}
            date={date}
          />
        ) : (
          <div
            className={cn("flex min-w-0 flex-1 gap-4", split === "stack" ? "flex-col" : "flex-row")}
          >
            <PaneView {...paneProps("1", p1, t("files.firstPane"))} />
            {split && <PaneView {...paneProps("2", p2, t("files.secondPane"))} />}
          </div>
        )}
        {!mode && desktop && infoPref === "on" && (
          <aside
            aria-label={t("files.info")}
            className="panel w-72 shrink-0 overflow-y-auto p-4"
            data-testid="files-info"
          >
            {info}
          </aside>
        )}
      </div>

      <Sheet open={foldersSheet} onOpenChange={setFoldersSheet}>
        <SheetContent side="left" className="overflow-y-auto">
          <SheetHeader>
            <SheetTitle>{t("files.folders")}</SheetTitle>
            <SheetDescription className="sr-only">{t("files.folders")}</SheetDescription>
          </SheetHeader>
          <div className="px-2 pb-4">
            <NavTree
              current={mode ? null : focusedPane.path}
              onGo={(p) => {
                if (mode) setSearch(leave);
                focusedPane.go(p);
                setFoldersSheet(false);
              }}
              onReveal={(p) => {
                reveal(p);
                setFoldersSheet(false);
              }}
              onTrash={() => {
                setSearch({ ...leave, trash: true });
                setFoldersSheet(false);
              }}
              trashOpen={mode === "trash"}
              onRecent={() => {
                setSearch({ ...leave, recent: true });
                setFoldersSheet(false);
              }}
              recentOpen={mode === "recent"}
            />
          </div>
        </SheetContent>
      </Sheet>
      <Sheet open={!desktop && infoSheet} onOpenChange={setInfoSheet}>
        <SheetContent side="bottom" className="max-h-[85dvh] overflow-y-auto">
          <SheetHeader>
            <SheetTitle>{t("files.info")}</SheetTitle>
            <SheetDescription className="sr-only">{t("files.info")}</SheetDescription>
          </SheetHeader>
          <div className="px-4 pb-6" data-testid="files-info">
            {info}
          </div>
        </SheetContent>
      </Sheet>

      <QuickLook
        files={lookFiles}
        index={look?.index ?? null}
        onIndex={(index) => {
          if (!look) return;
          setLook({ ...look, index });
          const f = lookFiles[index];
          if (!f) return;
          touch(f.path);
          if (look.pane !== "found") (look.pane === "1" ? p1 : p2).select(f.path, "only");
        }}
        onClose={() => setLook(null)}
        size={size}
      />
      <CompressDialog item={compressing} onClose={() => setCompressing(null)} />
      <ShareDialog item={sharing} onClose={() => setSharing(null)} date={date} />
      {actions.dialogs}
      <input
        ref={filesInput}
        type="file"
        multiple
        hidden
        onChange={(e) => {
          void actions.upload(uploadTo, pickedFiles(e.target.files));
          e.target.value = "";
        }}
      />
      <input
        ref={folderInput}
        type="file"
        hidden
        // A folder picker, supported by every current browser.
        webkitdirectory=""
        onChange={(e) => {
          void actions.upload(uploadTo, pickedFiles(e.target.files));
          e.target.value = "";
        }}
      />
      <ShortcutsDialog open={shortcuts} onClose={() => setShortcuts(false)} />
      <MountDialog open={mounting} onClose={() => setMounting(false)} />
    </div>
  );
}

/** The last column of the Columns view: the selected file, large, with its size and date. */
function ColumnPreview({
  item,
  size,
  date,
}: {
  item: FilesItem;
  size: (n: number) => string;
  date: (iso: string) => string;
}) {
  return (
    <div className="grid gap-2 text-sm">
      <ItemVisual
        item={item}
        className="aspect-square w-full rounded-xl bg-secondary/60"
        iconClassName="size-16"
      />
      <p className="font-medium break-words">{item.name}</p>
      <p className="text-muted-foreground tabular-nums">
        {item.type === "file" ? size(item.size) : null}
        {item.modified_at ? ` · ${date(item.modified_at)}` : null}
      </p>
    </div>
  );
}
