import { type FilesTrashItem, selectItems, useFilesOps, useFilesTrash } from "@homy/core";
import { Folder, RotateCcw, Trash2, X } from "lucide-react";
import { type MouseEvent, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { SpaceMark } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { pickMode, useEscapeSelecting } from "@/lib/selecting";
import { cn } from "@/lib/utils";
import { ItemVisual } from "./items";
import { useFilesNames } from "./names";

const NONE = { selected: [], anchor: null };

/**
 * The Trash: what was deleted from Files, and the photos and documents deleted from a mounted
 * drive, in the selected spaces the member edits. Restore puts things back; they go for good after 30 days.
 */
export function TrashView({
  size,
  date,
  onClose,
}: {
  size: (n: number) => string;
  date: (iso: string) => string;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const names = useFilesNames();
  const trash = useFilesTrash();
  const ops = useFilesOps();
  const [{ selected }, setSelection] = useState<{
    selected: string[];
    anchor: string | null;
  }>(NONE);
  const [confirm, setConfirm] = useState<{ ids: string[] | null } | null>(null);
  const items = trash.data ?? [];
  const clear = () => setSelection(NONE);
  useEscapeSelecting(selected.length > 0, clear);

  const restore = async (ids: string[]) => {
    try {
      const out = await ops.restore(ids);
      clear();
      toast.success(t("files.restored", { count: ids.length }), {
        description: out.done
          .map((d) => names.label(d.to ?? ""))
          .filter(Boolean)
          .join(", "),
      });
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };
  const purge = async (ids: string[] | null) => {
    try {
      if (ids) await ops.purge(ids);
      else await ops.emptyTrash();
      clear();
      toast.success(t("files.purged"));
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };
  const pick = (id: string, how: "toggle" | "extend") =>
    setSelection((s) =>
      selectItems(
        items.map((i) => i.id),
        s.selected,
        s.anchor,
        id,
        how,
      ),
    );
  /** A click on a row, apart from its own buttons and what their menus send here. */
  const onRow = (e: MouseEvent<HTMLElement>, id: string) => {
    const target = e.target as HTMLElement;
    if (!e.currentTarget.contains(target) || target.closest("button")) return;
    const how = pickMode(e, selected.length > 0);
    if (how) pick(id, how);
  };
  const actions = (i: FilesTrashItem): ItemActions => {
    const ids = selected.includes(i.id) && selected.length > 1 ? selected : [i.id];
    return [
      { label: t("files.restore"), icon: RotateCcw, onSelect: () => void restore(ids) },
      {
        label: t("files.deleteForever"),
        icon: X,
        destructive: true,
        separated: true,
        onSelect: () => setConfirm({ ids }),
      },
    ];
  };

  return (
    <section aria-label={t("files.trash")} className="panel flex min-w-0 flex-1 flex-col">
      <div className="flex flex-wrap items-center gap-2 border-b border-border/60 px-4 py-2.5">
        <h2 className="mr-auto text-base font-medium">{t("files.trash")}</h2>
        {selected.length > 0 && (
          <>
            <Button variant="outline" size="sm" onClick={() => void restore(selected)}>
              <RotateCcw />
              {t("files.restoreCount", { count: selected.length })}
            </Button>
            <Button variant="destructive" size="sm" onClick={() => setConfirm({ ids: selected })}>
              <X />
              {t("files.deleteForever")}
            </Button>
          </>
        )}
        <Button
          variant="destructive"
          size="sm"
          disabled={!items.length}
          onClick={() => setConfirm({ ids: null })}
        >
          <Trash2 />
          {t("files.emptyTrash")}
        </Button>
        <Button variant="ghost" size="sm" onClick={onClose}>
          {t("files.closeTrash")}
        </Button>
      </div>
      <p className="px-4 pt-3 text-sm text-muted-foreground">{t("files.trashHint")}</p>
      <div className="min-h-0 flex-1 overflow-auto p-2" data-testid="files-trash">
        {trash.isPending ? (
          <div className="grid gap-2 p-2">
            {[0, 1].map((i) => (
              <Skeleton key={i} className="h-10 rounded-lg" />
            ))}
          </div>
        ) : items.length === 0 ? (
          <div className="grid justify-items-center gap-3 p-10 text-center">
            <div className="tile size-12" style={tileStyle("files")}>
              <Trash2 className="size-6" />
            </div>
            <p className="text-muted-foreground">{t("files.trashEmpty")}</p>
          </div>
        ) : (
          <ul className="grid">
            {items.map((i) => {
              const on = selected.includes(i.id);
              return (
                <li key={i.id}>
                  <ItemMenu actions={actions(i)}>
                    {/* biome-ignore lint/a11y/noStaticElementInteractions: a shortcut to its checkbox */}
                    {/* biome-ignore lint/a11y/useKeyWithClickEvents: the checkbox takes the keys */}
                    <div
                      onClick={(e) => onRow(e, i.id)}
                      className={cn(
                        "flex items-center gap-3 rounded-lg px-3 py-2 text-sm select-none",
                        on ? "bg-primary/12" : "hover:bg-accent/70",
                        selected.length > 0 && "cursor-pointer",
                      )}
                    >
                      <Checkbox
                        checked={on}
                        onClick={(e) => pick(i.id, pickMode(e, true) ?? "toggle")}
                        aria-label={t("files.selectItem", { name: i.name })}
                      />
                      {i.kind === "folder" ? (
                        <Folder className="size-5 shrink-0 text-muted-foreground" aria-hidden />
                      ) : (
                        <ItemVisual
                          item={{
                            type: "file",
                            id: i.id,
                            item_id: i.id,
                            name: i.name,
                            path: i.name,
                            mime: i.mime ?? "",
                            size: i.size,
                            kind: "file",
                            encrypted: false,
                            storage: null,
                            has_thumb: false,
                            can_edit: true,
                            created_at: i.deleted_at,
                            modified_at: i.deleted_at,
                          }}
                          thumbs={false}
                          className="size-5 shrink-0"
                          iconClassName="size-5"
                        />
                      )}
                      <span className="grid min-w-0 flex-1">
                        <span className="truncate">{i.name}</span>
                        <span className="truncate text-xs text-muted-foreground">
                          {i.from
                            ? t("files.trashFrom", { path: names.label(i.from) })
                            : t(`files.was_${i.was}`, { defaultValue: "" })}
                        </span>
                      </span>
                      <SpaceMark still spaceId={i.space_id} />
                      <span className="hidden w-24 text-right text-muted-foreground tabular-nums sm:block">
                        {size(i.size)}
                      </span>
                      <span className="hidden w-52 truncate text-muted-foreground tabular-nums md:block">
                        {t("files.deletedOn", { date: date(i.deleted_at) })}
                      </span>
                      <ItemMenuButton actions={actions(i)} label={i.name} />
                    </div>
                  </ItemMenu>
                </li>
              );
            })}
          </ul>
        )}
      </div>
      <Dialog open={!!confirm} onOpenChange={(o) => !o && setConfirm(null)}>
        <DialogContent size="md">
          <DialogHeader>
            <DialogTitle>
              {confirm?.ids
                ? t("files.deleteForeverTitle", { count: confirm.ids.length })
                : t("files.emptyTrashTitle")}
            </DialogTitle>
            <DialogDescription>{t("files.deleteForeverBody")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="outline" onClick={() => setConfirm(null)}>
              {t("files.cancel")}
            </Button>
            <Button
              variant="destructive"
              onClick={() => {
                const ids = confirm?.ids ?? null;
                setConfirm(null);
                void purge(ids);
              }}
            >
              {confirm?.ids ? t("files.deleteForever") : t("files.emptyTrash")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </section>
  );
}
