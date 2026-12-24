import {
  type FilesFile,
  type FilesItem,
  formatBytes,
  splitFilesPath,
  useAppEnabled,
  useCurrentHousehold,
  useFilesDownload,
} from "@homy/core";
import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  CheckSquare,
  Columns2,
  Download,
  Expand,
  FileText,
  FolderTree,
  Image as ImageIcon,
  Info,
  Keyboard,
  PanelRight,
  Rows2,
  Shrink,
  Square,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { CompressDialog } from "@/apps/photos/compression";
import type { ItemActions } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { cn } from "@/lib/utils";
import { InfoPanel } from "./info";
import { ItemVisual } from "./items";
import { NavTree } from "./nav-tree";
import { PaneView } from "./pane";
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

export interface FilesSearch {
  path?: string;
  path2?: string;
  view?: FilesView;
  view2?: FilesView;
  split?: SplitMode;
}

const VIEWS = ["list", "icons", "columns"] as const;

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

/**
 * The household's files as a file manager: Photos, Documents and the Inbox by space, in list,
 * icon or column view, in one or two panes, with an info panel and Quick Look.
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
  const [selecting, setSelecting] = useState(false);
  const [zipping, setZipping] = useState(false);
  const [look, setLook] = useState<{ pane: "1" | "2"; index: number } | null>(null);
  const [compressing, setCompressing] = useState<{ id: string; name: string } | null>(null);
  const download = useFilesDownload();
  const role = useCurrentHousehold()?.role;
  const manager = role === "owner" || role === "admin";
  const photosOn = useAppEnabled("photos");
  const docsOn = useAppEnabled("documents");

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

  // `?` shows the shortcuts anywhere on the page (not while typing).
  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement;
      if (e.key !== "?" || el.closest("input, textarea, [contenteditable=true]")) return;
      e.preventDefault();
      setShortcuts(true);
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
  }, []);

  const filesOf = (p: Pane) =>
    p.items.filter((i): i is FilesItem & { type: "file" } => i.type === "file");
  const quickLook = (id: "1" | "2", item: FilesItem) => {
    if (item.type !== "file") return;
    const index = filesOf(id === "1" ? p1 : p2).findIndex((f) => f.path === item.path);
    if (index >= 0) setLook({ pane: id, index });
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
    (path: string, name: string): ItemActions => [
      { label: t("itemMenu.open"), icon: Expand, onSelect: () => (id === "1" ? p1 : p2).go(path) },
      desktop && {
        label: t("files.otherPane"),
        icon: Columns2,
        onSelect: () => openInOther(id, path),
      },
      {
        label: path ? t("files.downloadFolder") : t("files.downloadAll"),
        icon: Download,
        disabled: zipping,
        onSelect: () => void zipOf(() => download.zip(path), path ? name : "Homy"),
      },
      { label: t("files.getInfo"), icon: Info, onSelect: showInfo, separated: true },
    ];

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
          { label: t("files.getInfo"), icon: Info, onSelect: showInfo, separated: true },
        ];
      }
      return [
        { label: t("itemMenu.open"), icon: Expand, onSelect: () => quickLook(id, item) },
        { label: t("files.download"), icon: Download, onSelect: () => void saveFile(item) },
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

  const lookFiles = look ? filesOf(look.pane === "1" ? p1 : p2) : [];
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

  const paneProps = (id: "1" | "2", pane: Pane, label: string) => {
    const [only] = pane.selection;
    return {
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
    <div className="grid gap-4">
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
          {summary && summary.total_files > 0 && (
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
          <NavTree current={focusedPane.path} onGo={focusedPane.go} />
        </aside>
        <div
          className={cn("flex min-w-0 flex-1 gap-4", split === "stack" ? "flex-col" : "flex-row")}
        >
          <PaneView {...paneProps("1", p1, t("files.firstPane"))} />
          {split && <PaneView {...paneProps("2", p2, t("files.secondPane"))} />}
        </div>
        {desktop && infoPref === "on" && (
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
              current={focusedPane.path}
              onGo={(p) => {
                focusedPane.go(p);
                setFoldersSheet(false);
              }}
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
          if (f) (look.pane === "1" ? p1 : p2).select(f.path, "only");
        }}
        onClose={() => setLook(null)}
        size={size}
      />
      <CompressDialog item={compressing} onClose={() => setCompressing(null)} />
      <ShortcutsDialog open={shortcuts} onClose={() => setShortcuts(false)} />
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
        {item.type === "file" ? size(item.size) : null} · {date(item.modified_at)}
      </p>
    </div>
  );
}
