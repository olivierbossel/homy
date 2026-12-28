import {
  AISLES,
  type Aisle,
  type ShoppingItem,
  type Space,
  useAddShoppingItems,
  useClearShoppingList,
  useCreateShoppingList,
  useDefaultSpace,
  useDeleteShoppingItem,
  useDeleteShoppingList,
  useRenameShoppingList,
  useShoppingItems,
  useShoppingLists,
  useSpaceWord,
  useStaples,
  useUpdateShoppingItem,
} from "@homy/core";
import {
  Check,
  Expand,
  ListRestart,
  Loader2,
  MoreHorizontal,
  Pencil,
  Plus,
  Share2,
  ShoppingBasket,
  Store,
  Trash2,
} from "lucide-react";
import { useEffect, useId, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { PageHeader, PlaceMenu } from "@/components/page-bar";
import { SpaceMark, SpacePicker, useShareAction } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { cn } from "@/lib/utils";

type ListDialog =
  { mode: "new" } | { mode: "rename"; id: string; name: string; space: Space } | null;

export function ShoppingPage() {
  const { t } = useTranslation();
  const spaceWord = useSpaceWord();
  const share = useShareAction();
  const lists = useShoppingLists(t("shopping.defaultList"));
  const [listId, setListId] = useState<string | null>(null);
  const linked = useOpenParam("/shopping", undefined, {
    new: () => setListDialog({ mode: "new" }),
  });
  useEffect(() => {
    if (linked) setListId(linked.id);
  }, [linked]);
  const [listDialog, setListDialog] = useState<ListDialog>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [editing, setEditing] = useState<ShoppingItem | null>(null);
  const deleteList = useDeleteShoppingList();
  const all = lists.data ?? [];
  const current = all.find((l) => l.id === listId) ?? all[0];

  useEffect(() => {
    if (current && current.id !== listId) setListId(current.id);
  }, [current, listId]);

  const items = useShoppingItems(current?.id ?? null, true);
  const open = (items.data ?? []).filter((i) => !i.checked);
  const done = (items.data ?? []).filter((i) => i.checked);
  const byAisle = useMemo(() => {
    const map = new Map<string, ShoppingItem[]>();
    for (const i of open) map.set(i.aisle, [...(map.get(i.aisle) ?? []), i]);
    return [...map.entries()];
  }, [open]);

  return (
    <div className="mx-auto grid w-full max-w-3xl grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <PageHeader
        title={t("nav.shopping")}
        subtitle={
          current && (
            <p className="mt-1 text-muted-foreground">
              {open.length > 0
                ? t("shopping.toBuy", { count: open.length })
                : done.length > 0
                  ? t("shopping.allDone")
                  : "\u00a0"}
            </p>
          )
        }
        place={
          current && all.length > 1 ? (
            <PlaceMenu
              label={current.name}
              items={all.map((l) => ({
                label: l.name,
                checked: l.id === current.id,
                onSelect: () => setListId(l.id),
              }))}
            />
          ) : (
            current?.name
          )
        }
        main={{
          label: t("shopping.newList"),
          icon: Plus,
          onSelect: () => setListDialog({ mode: "new" }),
        }}
      />

      {all.length > 1 && (
        <nav
          className="relative flex gap-2 overflow-x-auto px-1 pb-1"
          aria-label={t("nav.shopping")}
        >
          {all.map((l) => (
            <ItemMenu
              key={l.id}
              actions={[
                { label: t("itemMenu.open"), icon: Expand, onSelect: () => setListId(l.id) },
                {
                  label: t("shopping.rename"),
                  icon: Pencil,
                  onSelect: () =>
                    setListDialog({
                      mode: "rename",
                      id: l.id,
                      name: l.name,
                      space: spaceWord(l.space_id),
                    }),
                },
                share.action({
                  kind: "shopping_list",
                  id: l.id,
                  name: l.name,
                  spaceId: l.space_id,
                }),
                share.space({
                  kind: "shopping_list",
                  id: l.id,
                  name: l.name,
                  spaceId: l.space_id,
                }),
                {
                  label: t("shopping.deleteList"),
                  icon: Trash2,
                  destructive: true,
                  separated: true,
                  onSelect: () => {
                    setListId(l.id);
                    setConfirmDelete(true);
                  },
                },
              ]}
            >
              <button
                type="button"
                onClick={() => setListId(l.id)}
                aria-current={l.id === current?.id}
                className={cn(
                  "flex h-(--control-sm) shrink-0 items-center gap-2 rounded-full px-4 text-sm ring-1 ring-border transition",
                  l.id === current?.id
                    ? "bg-primary text-primary-foreground ring-primary"
                    : "bg-card hover:bg-accent",
                )}
              >
                {l.name}
                <SpaceMark still spaceId={l.space_id} className="text-current opacity-70" />
                {l.open_count > 0 && (
                  <span className="tabular-nums opacity-70">{l.open_count}</span>
                )}
              </button>
            </ItemMenu>
          ))}
        </nav>
      )}

      {!current && lists.data ? (
        // Lists may be in spaces that aren't selected.
        <section className="panel grid justify-items-center gap-4 px-6 py-14 text-center">
          <span className="tile size-12 [&_svg]:size-5" style={tileStyle("shopping")}>
            <ShoppingBasket strokeWidth={1.75} />
          </span>
          <p className="max-w-md text-muted-foreground">{t("shopping.noLists")}</p>
        </section>
      ) : !current ? (
        <Skeleton className="h-64 rounded-3xl" />
      ) : (
        <>
          <section className="panel grid gap-4 p-(--panel-pad)">
            <div className="flex items-center gap-3">
              <span className="tile size-10 [&_svg]:size-4" style={tileStyle("shopping")}>
                <ShoppingBasket strokeWidth={1.75} />
              </span>
              <h2 className="min-w-0 truncate text-lg font-medium">{current.name}</h2>
              <SpaceMark
                name
                spaceId={current.space_id}
                item={{ kind: "shopping_list", id: current.id, name: current.name }}
              />
              <span className="flex-1" />
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <Button
                    variant="ghost"
                    size="icon"
                    className="size-(--control-sm) rounded-full"
                    aria-label={t("shopping.rename")}
                  >
                    <MoreHorizontal />
                  </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end">
                  <DropdownMenuItem
                    onSelect={() =>
                      setListDialog({
                        mode: "rename",
                        id: current.id,
                        name: current.name,
                        space: spaceWord(current.space_id),
                      })
                    }
                  >
                    <Pencil />
                    {t("shopping.rename")}
                  </DropdownMenuItem>
                  <DropdownMenuItem
                    onSelect={() =>
                      share
                        .action({
                          kind: "shopping_list",
                          id: current.id,
                          name: current.name,
                          spaceId: current.space_id,
                        })
                        .onSelect?.()
                    }
                  >
                    <Share2 />
                    {t("spaces.share")}
                  </DropdownMenuItem>
                  {all.length > 1 && (
                    <DropdownMenuItem variant="destructive" onSelect={() => setConfirmDelete(true)}>
                      <Trash2 />
                      {t("shopping.deleteList")}
                    </DropdownMenuItem>
                  )}
                </DropdownMenuContent>
              </DropdownMenu>
            </div>
            <QuickAdd listId={current.id} />
            <Staples listId={current.id} />
          </section>

          <section className="panel p-2 sm:p-4" data-arrow-nav="rows">
            {items.isLoading ? (
              <Skeleton className="m-2 h-32 rounded-2xl" />
            ) : open.length === 0 ? (
              <p className="px-4 py-6 text-sm text-muted-foreground">
                {done.length > 0 ? t("shopping.allDone") : t("shopping.empty")}
              </p>
            ) : (
              byAisle.map(([aisle, list]) => (
                <div key={aisle} className="pb-1">
                  <h3 className="px-4 pt-3 pb-1 text-xs font-medium text-muted-foreground">
                    {t(`shopping.aisles.${aisle}`)}
                  </h3>
                  <ul>
                    {list.map((i) => (
                      <li key={i.id}>
                        <ItemRow item={i} onEdit={() => setEditing(i)} />
                      </li>
                    ))}
                  </ul>
                </div>
              ))
            )}
          </section>

          {done.length > 0 && <Basket listId={current.id} items={done} onEdit={setEditing} />}
        </>
      )}

      <ListNameDialog
        state={listDialog}
        onClose={() => setListDialog(null)}
        onCreated={(id) => setListId(id)}
      />
      <ItemDialog item={editing} onClose={() => setEditing(null)} />
      {share.dialog}
      <Dialog open={confirmDelete} onOpenChange={setConfirmDelete}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>
              {t("shopping.deleteListConfirm", { name: current?.name ?? "" })}
            </DialogTitle>
          </DialogHeader>
          <DialogFooter>
            <Button
              variant="ghost"
              className="rounded-full"
              onClick={() => setConfirmDelete(false)}
            >
              {t("shopping.cancel")}
            </Button>
            <Button
              variant="destructive"
              className="rounded-full"
              disabled={deleteList.isPending}
              onClick={() =>
                current &&
                deleteList.mutate(current.id, {
                  onSuccess: () => {
                    setConfirmDelete(false);
                    setListId(null);
                  },
                  onError: (e) => toast.error(errorMessage(e, t)),
                })
              }
            >
              {t("shopping.deleteList")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

function QuickAdd({ listId }: { listId: string }) {
  const { t } = useTranslation();
  const add = useAddShoppingItems();
  const [text, setText] = useState("");
  const submit = () => {
    if (!text.trim()) return;
    add.mutate(
      { listId, text },
      {
        onSuccess: (r) => {
          setText("");
          if (r.skipped.length > 0)
            toast(t("shopping.alreadyThere", { names: r.skipped.join(", ") }));
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  };
  return (
    <form
      className="flex gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <Input
        value={text}
        onChange={(e) => setText(e.target.value)}
        placeholder={t("shopping.addPlaceholder")}
        aria-label={t("shopping.add")}
        className="h-12 rounded-full px-5 text-base"
        enterKeyHint="done"
      />
      <Button
        type="submit"
        className="h-12 shrink-0 sm:px-6"
        disabled={add.isPending || !text.trim()}
        aria-label={t("shopping.add")}
      >
        {add.isPending ? <Loader2 className="animate-spin" /> : <Plus />}
        {t("shopping.add")}
      </Button>
    </form>
  );
}

function Staples({ listId }: { listId: string }) {
  const { t } = useTranslation();
  const staples = useStaples(listId).data ?? [];
  const add = useAddShoppingItems();
  if (staples.length === 0) return null;
  return (
    <div className="grid gap-2">
      <p className="text-xs font-medium text-muted-foreground">{t("shopping.staples")}</p>
      <div className="flex flex-wrap gap-2">
        {staples.map((s) => (
          <button
            key={s.name}
            type="button"
            disabled={add.isPending}
            onClick={() => add.mutate({ listId, text: s.name })}
            className="inline-flex h-(--control-sm) items-center gap-1.5 rounded-full bg-secondary px-4 text-sm transition hover:bg-accent"
          >
            <Plus className="size-3.5 text-muted-foreground" />
            {s.name}
          </button>
        ))}
      </div>
    </div>
  );
}

function ItemRow({ item, onEdit }: { item: ShoppingItem; onEdit: () => void }) {
  const { t } = useTranslation();
  const update = useUpdateShoppingItem();
  const del = useDeleteShoppingItem();
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const toggle = () =>
    update.mutate({ id: item.id, listId: item.list_id, checked: !item.checked }, { onError });
  // What the item's context menu (right click, long press) and "…" button offer.
  const actions: ItemActions = [
    {
      label: item.checked ? t("shopping.backOnList") : t("shopping.toBasket"),
      icon: item.checked ? ListRestart : Check,
      onSelect: toggle,
    },
    { label: t("itemMenu.edit"), icon: Pencil, onSelect: onEdit },
    {
      label: t("shopping.moveToAisle"),
      icon: Store,
      items: AISLES.map((a) => ({
        label: t(`shopping.aisles.${a}`),
        disabled: a === item.aisle,
        onSelect: () => update.mutate({ id: item.id, listId: item.list_id, aisle: a }, { onError }),
      })),
    },
    {
      label: t("shopping.delete"),
      icon: Trash2,
      destructive: true,
      separated: true,
      // Awaited: the row unmounts once the list refetches, dropping `mutate` callbacks.
      onSelect: () =>
        del
          .mutateAsync(item.id)
          .then(() => toast.success(t("shopping.removed", { name: item.name })))
          .catch(onError),
    },
  ];
  return (
    <ItemMenu actions={actions}>
      <div className="flex items-center gap-1 rounded-row pr-2 transition hover:bg-accent/60">
        <button
          type="button"
          aria-pressed={item.checked}
          aria-label={item.name}
          onClick={toggle}
          className="grid size-12 shrink-0 place-items-center rounded-full"
        >
          <span
            className={cn(
              "grid size-6 place-items-center rounded-full ring-2 transition",
              item.checked
                ? "bg-primary text-primary-foreground ring-primary"
                : "ring-border hover:ring-foreground/40",
            )}
          >
            {item.checked && <Check className="size-3.5" strokeWidth={3} />}
          </span>
        </button>
        <button
          type="button"
          onClick={onEdit}
          className="flex min-w-0 flex-1 items-baseline gap-2 py-3 text-left"
        >
          <span className={cn("truncate", item.checked && "text-muted-foreground line-through")}>
            {item.name}
          </span>
          {item.quantity && (
            <span className="shrink-0 text-sm tabular-nums text-muted-foreground">
              {item.quantity}
            </span>
          )}
          {item.note && (
            <span className="truncate text-sm text-muted-foreground">· {item.note}</span>
          )}
        </button>
        <ItemMenuButton
          actions={actions}
          label={t("itemMenu.actions", { name: item.name })}
          className="size-(--control-sm) text-muted-foreground"
        />
      </div>
    </ItemMenu>
  );
}

function Basket({
  listId,
  items,
  onEdit,
}: {
  listId: string;
  items: ShoppingItem[];
  onEdit: (i: ShoppingItem) => void;
}) {
  const { t } = useTranslation();
  const clear = useClearShoppingList();
  return (
    <section className="panel p-2 sm:p-4">
      <div className="flex items-center justify-between gap-2 px-4 pt-2 pb-1">
        <h3 className="text-xs font-medium text-muted-foreground">
          {t("shopping.inBasket")} · {items.length}
        </h3>
        <Button
          variant="ghost"
          className="h-(--control-sm) rounded-full px-4"
          disabled={clear.isPending}
          // Awaited, not `mutate` callbacks: the basket unmounts once the list refetches empty,
          // which would drop an `onSuccess` passed to `mutate`.
          onClick={() =>
            clear
              .mutateAsync(listId)
              .then((r) => toast.success(t("shopping.cleared", { count: r.cleared })))
              .catch((e) => toast.error(errorMessage(e, t)))
          }
        >
          {clear.isPending ? <Loader2 className="animate-spin" /> : <Check />}
          {t("shopping.clear")}
        </Button>
      </div>
      <ul data-arrow-nav="rows">
        {items.map((i) => (
          <li key={i.id}>
            <ItemRow item={i} onEdit={() => onEdit(i)} />
          </li>
        ))}
      </ul>
    </section>
  );
}

function ItemDialog({ item, onClose }: { item: ShoppingItem | null; onClose: () => void }) {
  const { t } = useTranslation();
  const ids = useId();
  const update = useUpdateShoppingItem();
  const del = useDeleteShoppingItem();
  const [f, setF] = useState({ name: "", quantity: "", note: "", aisle: "other" as Aisle });

  useEffect(() => {
    if (item)
      setF({
        name: item.name,
        quantity: item.quantity,
        note: item.note,
        aisle: item.aisle as Aisle,
      });
  }, [item]);

  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const save = () => {
    if (!item || !f.name.trim()) return;
    update.mutate(
      {
        id: item.id,
        listId: item.list_id,
        name: f.name,
        quantity: f.quantity,
        note: f.note,
        ...(f.aisle !== item.aisle ? { aisle: f.aisle } : {}),
      },
      { onSuccess: onClose, onError },
    );
  };

  return (
    <Dialog open={!!item} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{item?.name}</DialogTitle>
          <DialogDescription className="sr-only">{t("shopping.item")}</DialogDescription>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            save();
          }}
        >
          <div className="grid grid-cols-[1fr_8rem] gap-3">
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-name`}>{t("shopping.item")}</Label>
              <Input
                id={`${ids}-name`}
                value={f.name}
                onChange={(e) => setF({ ...f, name: e.target.value })}
                className="h-11 rounded-xl"
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-qty`}>{t("shopping.quantity")}</Label>
              <Input
                id={`${ids}-qty`}
                value={f.quantity}
                onChange={(e) => setF({ ...f, quantity: e.target.value })}
                className="h-11 rounded-xl"
              />
            </div>
          </div>
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-note`}>{t("shopping.note")}</Label>
            <Input
              id={`${ids}-note`}
              value={f.note}
              onChange={(e) => setF({ ...f, note: e.target.value })}
              className="h-11 rounded-xl"
            />
          </div>
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-aisle`}>{t("shopping.aisle")}</Label>
            <Select value={f.aisle} onValueChange={(v) => setF({ ...f, aisle: v as Aisle })}>
              <SelectTrigger id={`${ids}-aisle`} className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {AISLES.map((a) => (
                  <SelectItem key={a} value={a}>
                    {t(`shopping.aisles.${a}`)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            <p className="text-xs text-muted-foreground">{t("shopping.aisleHint")}</p>
          </div>
          <DialogFooter className="gap-2 sm:justify-between">
            <Button
              type="button"
              variant="ghost"
              className="rounded-full text-destructive hover:text-destructive"
              disabled={del.isPending}
              onClick={() => item && del.mutate(item.id, { onSuccess: onClose, onError })}
            >
              <Trash2 />
              {t("shopping.delete")}
            </Button>
            <Button type="submit" className="rounded-full px-6" disabled={update.isPending}>
              {t("shopping.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function ListNameDialog({
  state,
  onClose,
  onCreated,
}: {
  state: ListDialog;
  onClose: () => void;
  onCreated: (id: string) => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const create = useCreateShoppingList();
  const rename = useRenameShoppingList();
  const defaultSpace = useDefaultSpace();
  const [name, setName] = useState("");
  const [space, setSpace] = useState<Space>(defaultSpace);
  useEffect(() => {
    if (!state) return;
    setName(state.mode === "rename" ? state.name : "");
    setSpace(state.mode === "rename" ? state.space : defaultSpace);
  }, [state, defaultSpace]);
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const submit = () => {
    if (!state || !name.trim()) return;
    if (state.mode === "rename")
      rename.mutate(
        { id: state.id, name, ...(space !== state.space && { space }) },
        { onSuccess: onClose, onError },
      );
    else
      create.mutate(
        { name, space },
        {
          onSuccess: (l) => {
            onCreated(l.id);
            onClose();
          },
          onError,
        },
      );
  };
  return (
    <Dialog open={!!state} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-sm">
        <DialogHeader>
          <DialogTitle>
            {state?.mode === "rename" ? t("shopping.rename") : t("shopping.newList")}
          </DialogTitle>
          <DialogDescription className="sr-only">{t("shopping.listName")}</DialogDescription>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-name`}>{t("shopping.listName")}</Label>
            <Input
              id={`${ids}-name`}
              value={name}
              autoFocus
              onChange={(e) => setName(e.target.value)}
              className="h-11 rounded-xl"
            />
          </div>
          <SpacePicker value={space} onChange={setSpace} />
          <DialogFooter>
            <Button type="button" variant="ghost" className="rounded-full" onClick={onClose}>
              {t("shopping.cancel")}
            </Button>
            <Button
              type="submit"
              className="rounded-full px-6"
              disabled={create.isPending || rename.isPending || !name.trim()}
            >
              {state?.mode === "rename" ? t("shopping.save") : t("shopping.create")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
