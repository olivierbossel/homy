import {
  type EditableFile,
  editableFile,
  editorKind,
  type FilesFile,
  type FilesItem,
  fileExtension,
  filesPlace,
  filesRoot,
  formatBytes,
  inFilesArea,
  parentFilesPath,
  useDefaultSpace,
  useFilesDownload,
  useFilesFavorites,
  useFilesRecents,
  useFilesSearch,
  useFilesTouch,
  useFilesTree,
  useSpaceByWord,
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
  FilePlus2,
  FolderInput,
  FolderOpen,
  FolderPlus,
  FolderTree,
  FolderUp,
  HardDrive,
  History,
  Info,
  Keyboard,
  NotebookPen,
  PanelRight,
  Pencil,
  PencilLine,
  Plus,
  Scissors,
  Search,
  Star,
  StarOff,
  Trash2,
  Upload,
} from "lucide-react";
import { type DragEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { openEditor, showVersions } from "@/components/editor/store";
import { useAfterClick } from "@/components/item-info";
import type { ItemActions } from "@/components/item-menu";
import { PageHeader } from "@/components/page-bar";
import { shareEntry, useShareFile } from "@/components/share/ways";
import { Button } from "@/components/ui/button";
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
import { useMedia } from "@/lib/media";
import { useEscapeSelecting } from "@/lib/selecting";
import { cn } from "@/lib/utils";
import { FoundView } from "./found";
import { InfoBeside, InfoPanel, useInfoTitle } from "./info";
import { foundDomId, paneDomId } from "./items";
import { MountDialog } from "./mount";
import { useFilesNames } from "./names";
import { NavTree } from "./nav-tree";
import { DRAG_TYPE, droppedFiles, pickedFiles, useFileActions } from "./ops";
import { type PaneKey, PaneView } from "./pane";
import { QuickLook } from "./quick-look";
import { saveBlob } from "./save";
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
  /** A file to show in its folder, once. */
  reveal?: string;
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
const SPLIT_KEYS = {
  off: "files.splitOff",
  side: "files.splitSide",
  stack: "files.splitStack",
} as const;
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
    reveal: str(s.reveal),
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

const newFile = (folder: string, name: string, mime: string): EditableFile => ({
  app: "files",
  id: null,
  fileId: null,
  name,
  mime,
  size: 0,
  folder,
});

/** What a member may do to an item, as the server will allow it. */
const changeable = (i: FilesItem) => i.can_edit && shareable(i);
/** Files and the folders members make can be shared by link; spaces can't. */
const shareable = (i: FilesItem) => i.type === "file" || i.kind === "folder";
const isZip = (i: FilesItem) => i.type === "file" && fileExtension(i.name) === "zip";

/**
 * The household's files as a file manager: the Files area of each space, in list, icon or column
 * view, in one or two panes, with an info panel, Quick Look, copy/cut/paste, drag and drop,
 * uploads and a Trash. Photos, documents and the Inbox stay in their own apps.
 */
export function FilesPage() {
  const { t, i18n } = useTranslation();
  const search = useSearch({ strict: false }) as FilesSearch;
  const navigate = useNavigate();
  const desktop = useIsDesktop();
  const names = useFilesNames();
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

  // With one space shown there is nothing to choose at the top: Files opens in it.
  const spaces = useFilesTree("").data?.folders ?? [];
  const top = spaces.length === 1 ? (spaces[0]?.path ?? "") : "";
  const p1 = usePane(
    "1",
    filesPlace(search.path),
    top,
    useCallback((p: string) => setSearch({ path: p }), [setSearch]),
    search.view,
    (v) => setSearch({ view: v }),
  );
  const p2 = usePane(
    "2",
    filesPlace(search.path2),
    top,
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
  const [infoPref, setInfoPref] = useLocalPref("info", "off", ["on", "off"]);
  const [infoSheet, setInfoSheet] = useState(false);
  // A click on a file shows its information, until it is closed or nothing is selected.
  const [peek, setPeek] = useState(false);
  const [foundPath, setFoundPath] = useState<string | null>(null);
  const afterClick = useAfterClick();
  const [foldersSheet, setFoldersSheet] = useState(false);
  const [shortcuts, setShortcuts] = useState(false);
  const [mounting, setMounting] = useState(false);
  const [selecting, setSelecting] = useState(false);
  const [zipping, setZipping] = useState(false);
  const [look, setLook] = useState<{
    pane: "1" | "2" | "found";
    index: number;
    /** A file that isn't in the pane's folder (Columns): shown without the others. */
    alone?: FilesFile;
  } | null>(null);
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
  const foundItems = useMemo<FilesItem[]>(
    () =>
      mode === "search"
        ? [
            ...(found.data?.folders ?? []).map((f) => ({ type: "folder" as const, ...f })),
            ...(found.data?.files ?? []).map((f) => ({ type: "file" as const, ...f })),
          ]
        : mode === "recent"
          ? (recents.data ?? []).map((f) => ({ type: "file" as const, ...f }))
          : [],
    [mode, found.data, recents.data],
  );
  const foundSelection = useMemo(
    () => foundItems.filter((i) => i.path === foundPath),
    [foundItems, foundPath],
  );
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
  const openMade = useRef(false);
  const actions = useFileActions((paths) => {
    if (openMade.current && paths[0]) return focusedPane.reveal(paths[0]);
    // Land on what was made or moved, when it is in the pane's folder.
    const here = paths.filter((p) => parentFilesPath(p) === focusedPane.path);
    if (here.length) focusedPane.setSelected(here);
  });
  const filesInput = useRef<HTMLInputElement>(null);
  const folderInput = useRef<HTMLInputElement>(null);
  const [uploadTo, setUploadTo] = useState("");
  const usual = useSpaceByWord()(useDefaultSpace());
  /** Where new things go: the folder on screen, or, from the list of spaces, the space new items
   * go to everywhere (Mine). `null` where the member may not add. */
  const addTo = (pane: Pane): string | null => {
    if (pane.path) return pane.tree.data?.can_edit ? pane.path : null;
    return usual?.role === "edit" ? `${usual.folder}/Files` : null;
  };
  /** Add from a pane; from the list of spaces, open where it went. */
  const adding = async (pane: Pane, run: () => Promise<unknown>) => {
    openMade.current = !pane.path;
    await run();
    openMade.current = false;
  };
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
  // Details in Options keeps the panel open; a click on a file opens it for that file. It is beside
  // the list where there is room, else in a drawer.
  const pinned = desktop && infoPref === "on";
  const roomy = useMedia("(min-width: 88rem)") && split !== "side";
  const described = mode ? foundSelection : focusedPane.selection;
  const peeking = peek && described.length > 0;
  const infoBeside = mode ? peeking && (pinned || roomy) : pinned || (peeking && roomy);
  const infoDrawer = !infoBeside && (peeking || (!desktop && infoSheet));
  useEffect(() => {
    if (peek && described.length === 0) setPeek(false);
  }, [peek, described.length]);
  const hideInfo = () => {
    afterClick.cancel();
    setPeek(false);
    setInfoSheet(false);
  };
  const closeInfo = () => {
    hideInfo();
    if (!mode) setInfoPref("off");
  };
  const toggleInfo = () => {
    if (infoBeside || infoDrawer) closeInfo();
    else if (mode) setPeek(true);
    else showInfo();
  };
  const toggleSelecting = () => {
    if (selecting) focusedPane.clear();
    setSelecting(!selecting);
  };
  useEscapeSelecting(selecting && !mode, toggleSelecting);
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
    setLook(index < 0 ? { pane: id, index: 0, alone: item } : { pane: id, index });
    touch(item.path);
  };
  /** Back to the panes, on the folder of `path` with it selected. */
  const reveal = (path: string) => {
    setSearch(leave);
    focusedPane.reveal(path);
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each link
  useEffect(() => {
    if (!search.reveal) return;
    touch(search.reveal);
    setSearch({ reveal: undefined });
    reveal(search.reveal);
  }, [search.reveal]);
  const sharedFile = useShareFile();
  const shareAction = (item: FilesItem) =>
    shareable(item) && shareEntry(t, sharedFile(item, item.type !== "file"));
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
  const show = (id: "1" | "2") => (item: FilesFile) => {
    const pane = id === "1" ? p1 : p2;
    if (pane.view === "columns") {
      // The last column shows the selected file; one of a folder above is selected there first.
      if (parentFilesPath(item.path) !== pane.path) afterClick.wait(() => pane.reveal(item.path));
    } else if (!infoBeside) afterClick.wait(() => setPeek(true));
  };
  const showFound = (item: FilesFile) => {
    setFoundPath(item.path);
    if (!infoBeside) afterClick.wait(() => setPeek(true));
  };
  const open = (id: "1" | "2") => (item: FilesItem) => {
    afterClick.cancel();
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
      return void zipOf(() => download.zip(only.path), names.of(only));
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
      const target = path === pane.path ? addTo(pane) : null;
      return [
        { label: t("itemMenu.open"), icon: Expand, onSelect: () => pane.go(path) },
        desktop && {
          label: t("files.otherPane"),
          icon: Columns2,
          onSelect: () => openInOther(id, path),
        },
        target !== null && {
          label: t("files.newFolder"),
          icon: FolderPlus,
          separated: true,
          onSelect: () => void adding(pane, () => actions.newFolder(target)),
        },
        ...(target !== null ? newFiles(target) : []),
        writable && {
          label: actions.clipboard
            ? t("files.pasteCount", { count: actions.clipboard.paths.length })
            : t("files.paste"),
          icon: ClipboardPaste,
          disabled: !actions.clipboard || actions.busy,
          onSelect: () => void actions.paste(path),
        },
        target !== null && {
          label: t("files.uploadFiles"),
          icon: Upload,
          onSelect: () => pickUpload(target, false),
        },
        target !== null && {
          label: t("files.uploadFolder"),
          icon: FolderUp,
          onSelect: () => pickUpload(target, true),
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

  /** New files, which open in the editor and are stored at the first save. */
  const newFiles = (folder: string): ItemActions => [
    {
      label: t("editor.newMarkdown"),
      icon: NotebookPen,
      onSelect: () => openEditor(newFile(folder, t("editor.untitledNote"), "text/markdown")),
    },
    {
      label: t("editor.newText"),
      icon: FilePlus2,
      onSelect: () => openEditor(newFile(folder, t("editor.untitledText"), "text/plain")),
    },
  ];

  /** Edit a file and see its earlier versions, for who may change it. */
  const contentActions = (item: FilesItem): ItemActions =>
    item.type === "file" && item.can_edit
      ? [
          !!editorKind(item.mime, item.name) && {
            label: t("editor.edit"),
            icon: PencilLine,
            onSelect: () => openEditor(editableFile(item)),
          },
          {
            label: t("editor.versions"),
            icon: History,
            onSelect: () => showVersions(editableFile(item)),
          },
        ]
      : [];

  /** Cut, copy, compress and delete, for an item or the selection. */
  const editActions = (id: "1" | "2", items: FilesItem[]): ItemActions => {
    const pane = id === "1" ? p1 : p2;
    const paths = items.map((i) => i.path);
    const first = items[0];
    const zipTo =
      pane.tree.data?.can_edit && inFilesArea(pane.path)
        ? pane.path
        : first
          ? filesRoot(first.path)
          : "";
    return [
      items.every(changeable) && {
        label: t("files.cut"),
        icon: Scissors,
        separated: true,
        onSelect: () => actions.cut(paths),
      },
      {
        label: t("files.copy"),
        icon: Copy,
        separated: !items.every(changeable),
        onSelect: () => actions.copy(paths),
      },
      desktop &&
        split &&
        items.every(changeable) && {
          label: t("files.moveToOther"),
          icon: FolderInput,
          onSelect: () => void actions.transfer(paths, (id === "1" ? p2 : p1).path, false),
        },
      items.length === 1 &&
        first &&
        changeable(first) && {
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
      items.every(changeable) && {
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
            onSelect: () => downloadItems(pane.selection, names.last(pane.path) || "Homy"),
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
            onSelect: () => void zipOf(() => download.zip(item.path), names.of(item)),
          },
          favoriteAction(item.path),
          shareAction(item),
          item.can_edit &&
            !!actions.clipboard && {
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
        ...contentActions(item),
        { label: t("files.download"), icon: Download, onSelect: () => void saveFile(item) },
        favoriteAction(item.path),
        shareAction(item),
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
    return folderActions(id)(pane.path, names.last(pane.path) || t("nav.files"));
  };

  /** A search result or a recent file: open it, show it in its folder, and what files do. */
  const foundActions = (item: FilesItem): ItemActions => [
    {
      label: t("itemMenu.open"),
      icon: Expand,
      onSelect: () => openFound(item),
    },
    ...contentActions(item),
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
          onSelect: () => void zipOf(() => download.zip(item.path), names.of(item)),
        },
    favoriteAction(item.path),
    shareAction(item),
    ...editActions(focusedId, [item]),
    item.type === "file" && {
      label: t("files.getInfo"),
      icon: Info,
      onSelect: () => showFound(item),
      separated: true,
    },
  ];
  const openFound = (item: FilesItem) => {
    afterClick.cancel();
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
                name: names.last(search.within || focusedPane.path),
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

  const lookFiles = !look ? [] : look.alone ? [look.alone] : lookable(look.pane);
  const folderName = (p: Pane) => names.last(p.path) || t("nav.files");
  const infoTitle = useInfoTitle();
  const infoProps = {
    folder: focusedPane.tree.data,
    folderName: folderName(focusedPane),
    size,
    date,
    onOpen: (item: FilesItem) => {
      // A drawer leaves; a panel beside the list stays.
      if (infoDrawer) hideInfo();
      quickLook(mode ? "found" : focusedId, item);
    },
  };
  const summary = focusedPane.tree.data;
  const addHere = addTo(focusedPane);
  const selectedCount = focusedPane.selected.length;

  /** Keys of a pane that change files (Cmd-C, Cmd-X, Cmd-V, F2, Delete…). */
  const onKey = (id: "1" | "2") => (key: PaneKey) => {
    const pane = id === "1" ? p1 : p2;
    const items = pane.selection;
    const paths = items.map((i) => i.path);
    const writable = !!pane.tree.data?.can_edit;
    const target = addTo(pane);
    switch (key) {
      case "copy":
        if (paths.length) actions.copy(paths);
        return;
      case "cut":
        if (paths.length && items.every(changeable)) actions.cut(paths);
        return;
      case "paste":
        if (writable) void actions.paste(pane.path);
        return;
      case "rename": {
        const [one] = items;
        if (items.length === 1 && one && changeable(one)) void actions.rename(one.path);
        return;
      }
      case "delete":
        if (paths.length && items.every(changeable)) void actions.trash(paths);
        return;
      case "newFolder":
        if (target !== null) void adding(pane, () => actions.newFolder(target));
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
      onSelecting: () => setSelecting(true),
      onShow: show(id),
      onOpen: open(id),
      onQuickLook: (item: FilesItem) => quickLook(id, item),
      onToggleInfo: toggleInfo,
      actionsFor: actionsFor(id),
      folderActions: folderActions(id),
      selectionActions: selectionActions(id),
      size,
      date,
      // Columns end with the selected file, as in a file manager, unless the panel shows it.
      preview:
        pane.view === "columns" &&
        pane.selection.length === 1 &&
        only?.type === "file" &&
        !(infoBeside && focusedPane === pane) ? (
          <div className="grid gap-5" data-testid="files-column-info">
            <h2 className="text-lg leading-tight font-medium break-words">{only.name}</h2>
            <InfoPanel
              {...infoProps}
              selection={pane.selection}
              onOpen={(item) => quickLook(id, item)}
            />
          </div>
        ) : null,
    };
  };

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)" data-page-shortcuts>
      <PageHeader
        title={t("nav.files")}
        className="pb-1"
        toolsClassName="w-full sm:w-auto"
        subtitle={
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
        }
        place={
          selectedCount > 0
            ? t("files.selected", { count: selectedCount })
            : folderName(focusedPane)
        }
        search={{ value: text, onChange: setText, label: t("files.search"), field: searchBox }}
        actions={[
          {
            label: selecting ? t("files.doneSelecting") : t("files.select"),
            icon: CheckSquare,
            onSelect: toggleSelecting,
          },
          !mode &&
            !!summary?.total_files && {
              label: focusedPane.path ? t("files.downloadFolder") : t("files.downloadAll"),
              icon: Download,
              disabled: zipping,
              onSelect: () =>
                void zipOf(
                  () => download.zip(focusedPane.path),
                  focusedPane.path ? folderName(focusedPane) : "Homy",
                ),
            },
          {
            label: t("files.toggleInfo"),
            icon: PanelRight,
            checked: infoBeside || infoDrawer,
            separated: true,
            onSelect: toggleInfo,
          },
          desktop && {
            label: t("files.split"),
            icon: Columns2,
            items: (["off", "side", "stack"] as const).map((v) => ({
              label: t(SPLIT_KEYS[v]),
              checked: (split ?? "off") === v,
              onSelect: () => {
                setSearch({ split: v === "off" ? undefined : v });
                if (v === "off") setFocusedId("1");
              },
            })),
          },
          desktop && {
            label: t("mount.title"),
            icon: HardDrive,
            separated: true,
            onSelect: () => setMounting(true),
          },
          desktop && {
            label: t("files.shortcuts"),
            icon: Keyboard,
            onSelect: () => setShortcuts(true),
          },
        ]}
        extra={
          !desktop && {
            label: t("files.folders"),
            icon: FolderTree,
            onSelect: () => setFoldersSheet(true),
          }
        }
        main={
          selecting
            ? { label: t("files.doneSelecting"), icon: CheckSquare, onSelect: toggleSelecting }
            : !mode &&
              addHere !== null && {
                label: t("files.add"),
                icon: Plus,
                disabled: actions.busy,
                items: [
                  {
                    label: t("files.uploadFiles"),
                    icon: Upload,
                    onSelect: () => pickUpload(addHere, false),
                  },
                  {
                    label: t("files.uploadFolder"),
                    icon: FolderUp,
                    onSelect: () => pickUpload(addHere, true),
                  },
                  {
                    label: t("files.newFolder"),
                    icon: FolderPlus,
                    onSelect: () => void adding(focusedPane, () => actions.newFolder(addHere)),
                  },
                  ...newFiles(addHere),
                ],
              }
        }
      >
        <div className="relative w-full sm:w-72">
          <Search
            className="pointer-events-none absolute top-1/2 left-4 size-4 -translate-y-1/2 text-muted-foreground"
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
            className="rounded-full pl-11"
          />
        </div>
        {/* Not for one clicked file: the header would grow and move it from under a second click. */}
        {selectedCount > (selecting ? 0 : 1) && !mode && (
          <Button
            variant="outline"
            disabled={zipping}
            onClick={() => downloadItems(focusedPane.selection, folderName(focusedPane))}
          >
            <Download />
            {zipping ? t("files.zipping") : t("files.downloadSelection", { count: selectedCount })}
          </Button>
        )}
      </PageHeader>

      <div className="flex lg:h-[calc(100dvh-17rem)] lg:min-h-[28rem]">
        <aside className="panel mr-(--gutter) hidden w-72 shrink-0 overflow-y-auto p-3 lg:block">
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
            loading={mode === "search" ? found.isPending : recents.isPending}
            empty={mode === "recent" ? t("files.recentsEmpty") : t("files.noResults")}
            filters={searchFilters}
            shown={infoBeside || infoDrawer ? (foundPath ?? undefined) : undefined}
            onShow={showFound}
            onOpen={openFound}
            actionsFor={foundActions}
            onClose={() => setSearch(leave)}
            size={size}
            date={date}
          />
        ) : (
          <div
            className={cn(
              "flex min-w-0 flex-1 gap-(--gutter)",
              split === "stack" ? "flex-col" : "flex-row",
            )}
          >
            <PaneView {...paneProps("1", p1, t("files.firstPane"))} />
            {split && <PaneView {...paneProps("2", p2, t("files.secondPane"))} />}
          </div>
        )}
        <InfoBeside
          {...infoProps}
          selection={infoBeside ? described : null}
          onClose={() => {
            closeInfo();
            const back = mode
              ? foundDomId(foundPath ?? "")
              : paneDomId(focusedPane === p2 ? "2" : "1");
            document.getElementById(back)?.focus({ preventScroll: true });
          }}
        />
      </div>

      <Sheet open={foldersSheet} onOpenChange={setFoldersSheet}>
        <SheetContent side="left" className="overflow-y-auto">
          <SheetHeader>
            <SheetTitle>{t("files.folders")}</SheetTitle>
            <SheetDescription className="sr-only">{t("files.folders")}</SheetDescription>
          </SheetHeader>
          <div className="px-3 pb-6">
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
      <Sheet open={infoDrawer} onOpenChange={(o) => !o && hideInfo()}>
        <SheetContent
          side={desktop ? "right" : "bottom"}
          className={cn("overflow-y-auto", !desktop && "max-h-[85dvh]")}
          data-testid="files-info"
        >
          <SheetHeader>
            <SheetTitle className="pr-10 break-words">
              {infoTitle(described, infoProps.folderName)}
            </SheetTitle>
            <SheetDescription className="sr-only">{t("files.info")}</SheetDescription>
          </SheetHeader>
          <div className="px-6 pb-8">
            <InfoPanel {...infoProps} selection={described} />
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
      {actions.dialogs}
      <input
        ref={filesInput}
        type="file"
        multiple
        hidden
        onChange={(e) => {
          const files = pickedFiles(e.target.files);
          void adding(focusedPane, () => actions.upload(uploadTo, files));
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
          const files = pickedFiles(e.target.files);
          void adding(focusedPane, () => actions.upload(uploadTo, files));
          e.target.value = "";
        }}
      />
      <ShortcutsDialog open={shortcuts} onClose={() => setShortcuts(false)} />
      <MountDialog open={mounting} onClose={() => setMounting(false)} />
    </div>
  );
}
