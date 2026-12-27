import {
  type AddressBook,
  AGENT_ACCESS,
  type AgentAccess,
  type Color,
  type Space,
  useAddressBooks,
  useCanManageFamilyBooks,
  useCreateAddressBook,
  useDefaultSpace,
  useDeleteAddressBook,
  useOwnership,
  useSelectedSpaceIds,
  useSpaceOf,
  useSpaceWord,
  useUpdateAddressBook,
} from "@homy/core";
import {
  Bot,
  Download,
  Eye,
  EyeOff,
  Filter,
  Loader2,
  Lock,
  Plus,
  Settings2,
  Trash2,
  Upload,
  Users,
} from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ColorDot, ColorPicker, colorStyle } from "@/components/color-picker";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { AddingTo, SpaceMark, SpacePicker } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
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
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";

/** May I change this book's settings (not just hide it)? */
export function useCanEditBook(b: AddressBook | null | undefined): boolean {
  const manager = useCanManageFamilyBooks();
  const at = useSpaceOf()(b?.space_id);
  return !!b && ((at.ownership !== "family" && at.space?.role === "edit") || manager);
}

export type BookActions = {
  /** The book the list shows alone, if any. */
  only: string | null;
  onOnly: (id: string | null) => void;
  onSettings: (b: AddressBook) => void;
  onImport: (b: AddressBook) => void;
  onExport: (b: AddressBook) => void;
};

/** The address books panel: Family's then mine, each with show/hide and its actions. */
export function BookList(actions: BookActions) {
  const { t } = useTranslation();
  const books = useAddressBooks();
  const [creating, setCreating] = useState(false);
  const own = useOwnership();
  // Books of spaces that aren't selected stay out of the panel (settings and pickers still list them).
  const shownSpaces = useSelectedSpaceIds();
  const shown = (books.data ?? []).filter((b) => shownSpaces.has(b.space_id));
  const family = shown.filter((b) => own(b.space_id) === "family");
  const mine = shown.filter((b) => own(b.space_id) !== "family");

  return (
    <section className="panel grid gap-3 p-(--panel-pad) lg:self-start" aria-labelledby="book-list">
      <div className="flex items-center justify-between gap-2 px-3">
        <h2 id="book-list" className="text-lg font-medium">
          {t("contacts.books.title")}
        </h2>
        <Button
          variant="ghost"
          size="icon"
          className="size-(--control-sm) rounded-full"
          onClick={() => setCreating(true)}
          aria-label={t("contacts.books.new")}
        >
          <Plus />
        </Button>
      </div>
      {books.isLoading ? (
        <Skeleton className="h-24 rounded-2xl" />
      ) : (
        [
          { key: "mine", icon: Lock, list: mine },
          { key: "family", icon: Users, list: family },
        ].map(
          (g) =>
            g.list.length > 0 && (
              <div key={g.key} className="grid gap-0.5">
                <p className="flex items-center gap-1.5 px-3 text-xs font-medium text-muted-foreground uppercase">
                  <g.icon className="size-3" aria-hidden />
                  {t(`contacts.books.${g.key}`)}
                </p>
                <ul className="grid gap-0.5">
                  {g.list.map((b) => (
                    <BookRow key={b.id} b={b} {...actions} />
                  ))}
                </ul>
              </div>
            ),
        )
      )}
      <NewBookDialog open={creating} onClose={() => setCreating(false)} />
    </section>
  );
}

function BookRow({
  b,
  only,
  onOnly,
  onSettings,
  onImport,
  onExport,
}: { b: AddressBook } & BookActions) {
  const { t } = useTranslation();
  const update = useUpdateAddressBook();
  const [deleting, setDeleting] = useState(false);
  const canEdit = useCanEditBook(b);
  const toggle = () =>
    update.mutate(
      { id: b.id, hidden: !b.hidden },
      { onError: (e) => toast.error(errorMessage(e, t)) },
    );
  const actions: ItemActions = [
    {
      label: only === b.id ? t("contacts.books.showAll") : t("contacts.books.only"),
      icon: Filter,
      onSelect: () => onOnly(only === b.id ? null : b.id),
    },
    { label: t("contacts.books.settings"), icon: Settings2, onSelect: () => onSettings(b) },
    {
      label: b.hidden ? t("contacts.books.show") : t("contacts.books.hide"),
      icon: b.hidden ? Eye : EyeOff,
      onSelect: toggle,
    },
    !b.read_only && {
      label: t("contacts.books.importInto"),
      icon: Download,
      onSelect: () => onImport(b),
    },
    { label: t("contacts.books.export"), icon: Upload, onSelect: () => onExport(b) },
    canEdit &&
      !b.is_default && {
        label: t("contacts.books.delete"),
        icon: Trash2,
        destructive: true,
        separated: true,
        onSelect: () => setDeleting(true),
      },
  ];

  return (
    <li>
      <ItemMenu actions={actions}>
        <div
          className={cn(
            "group flex items-center gap-1 rounded-2xl pr-1 transition hover:bg-accent",
            only === b.id && "bg-accent",
          )}
          data-testid="book-row"
        >
          <button
            type="button"
            onClick={toggle}
            aria-pressed={!b.hidden}
            aria-label={`${b.name}: ${b.hidden ? t("contacts.books.hidden") : t("contacts.books.shown")}`}
            className="flex min-h-(--control-sm) min-w-0 flex-1 items-center gap-3 rounded-2xl px-3 py-2 text-left"
          >
            <span
              style={colorStyle(b.color)}
              aria-hidden
              className={cn(
                "grid size-4 shrink-0 place-items-center rounded-[5px] ring-[1.5px] ring-(--cal-ink) ring-inset",
                !b.hidden && "bg-(--cal-ink)",
              )}
            />
            <span className={cn("truncate", b.hidden && "text-muted-foreground")}>{b.name}</span>
            <SpaceMark still spaceId={b.space_id} />
            <span className="text-xs text-muted-foreground tabular-nums">{b.count}</span>
            {b.agent_access !== "none" && (
              <Bot
                className="ml-auto size-3.5 shrink-0 text-muted-foreground"
                aria-label={t(`contacts.books.accessShort.${b.agent_access}`)}
              />
            )}
          </button>
          <ItemMenuButton
            actions={actions}
            label={`${t("contacts.books.more")}: ${b.name}`}
            className="size-(--control-sm) opacity-70 group-hover:opacity-100 pointer-coarse:opacity-100 focus-visible:opacity-100"
          />
        </div>
      </ItemMenu>
      <DeleteBookDialog b={deleting ? b : null} onClose={() => setDeleting(false)} />
    </li>
  );
}

function DeleteBookDialog({ b, onClose }: { b: AddressBook | null; onClose: () => void }) {
  const { t } = useTranslation();
  const del = useDeleteAddressBook();
  return (
    <Dialog open={!!b} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("contacts.books.deleteConfirm", { name: b?.name ?? "" })}</DialogTitle>
          <DialogDescription>
            {t("contacts.books.deleteHint", { count: b?.count ?? 0 })}
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="ghost" className="rounded-full" onClick={onClose}>
            {t("contacts.cancel")}
          </Button>
          <Button
            variant="destructive"
            className="rounded-full"
            disabled={del.isPending}
            onClick={() =>
              b &&
              del.mutate(b.id, {
                onSuccess: () => {
                  toast.success(t("contacts.books.deleted"));
                  onClose();
                },
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            {t("contacts.books.delete")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function AccessPicker({
  value,
  onChange,
  disabled,
}: {
  value: AgentAccess;
  onChange: (a: AgentAccess) => void;
  disabled?: boolean;
}) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <div className="grid gap-2">
      <Label htmlFor={id} className="flex items-center gap-1.5">
        <Bot className="size-4" aria-hidden />
        {t("contacts.books.agent")}
      </Label>
      <Select value={value} onValueChange={(v) => onChange(v as AgentAccess)} disabled={disabled}>
        <SelectTrigger id={id} className="w-full">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {AGENT_ACCESS.map((a) => (
            <SelectItem key={a} value={a}>
              {t(`contacts.books.access.${a}`)}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      <p className="text-xs text-muted-foreground">{t("contacts.books.agentHint")}</p>
    </div>
  );
}

function NewBookDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const ids = useId();
  const manager = useCanManageFamilyBooks();
  const create = useCreateAddressBook();
  const [name, setName] = useState("");
  const [color, setColor] = useState<Color>("blue");
  const preferred = useDefaultSpace();
  const initial = preferred === "family" && !manager ? "mine" : preferred;
  const [space, setSpace] = useState<Space>(initial);
  const [access, setAccess] = useState<AgentAccess>("read");

  useEffect(() => {
    if (!open) return;
    setName("");
    setColor("blue");
    setSpace(initial);
    setAccess("read");
  }, [open, initial]);

  const submit = () => {
    if (!name.trim()) {
      toast.error(t("validation.required"));
      return;
    }
    create.mutate(
      { name, color, space: manager ? space : "mine", agent_access: access },
      {
        onSuccess: () => {
          toast.success(t("contacts.books.created"));
          onClose();
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  };

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="max-h-[90dvh] overflow-y-auto sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{t("contacts.books.new")}</DialogTitle>
          <DialogDescription>{t("contacts.books.newHint")}</DialogDescription>
        </DialogHeader>
        <form
          className="grid gap-5"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-name`}>{t("contacts.books.name")}</Label>
            <Input
              id={`${ids}-name`}
              value={name}
              autoFocus
              onChange={(e) => setName(e.target.value)}
              className="h-11 rounded-xl"
            />
          </div>
          <ColorPicker value={color} onChange={setColor} />
          {manager ? (
            <SpacePicker value={space} onChange={setSpace} />
          ) : (
            <p className="text-sm text-muted-foreground">
              {t("spaces.mineHint")} {t("contacts.books.familyOnlyAdmins")}
            </p>
          )}
          <AccessPicker value={access} onChange={setAccess} />
          <DialogFooter>
            <Button type="button" variant="ghost" className="rounded-full" onClick={onClose}>
              {t("contacts.cancel")}
            </Button>
            <Button type="submit" className="rounded-full" disabled={create.isPending}>
              {create.isPending && <Loader2 className="animate-spin" />}
              {t("contacts.books.create")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export function BookSettingsSheet({ b, onClose }: { b: AddressBook | null; onClose: () => void }) {
  const { t } = useTranslation();
  const spaceWord = useSpaceWord();
  const ids = useId();
  const manager = useCanManageFamilyBooks();
  const canEdit = useCanEditBook(b);
  const update = useUpdateAddressBook();
  const [name, setName] = useState("");
  const [deleting, setDeleting] = useState(false);

  useEffect(() => {
    if (b) setName(b.name);
  }, [b]);

  const save = (body: Parameters<typeof update.mutate>[0]) =>
    update.mutate(body, {
      onSuccess: () => toast.success(t("contacts.books.saved")),
      onError: (e) => toast.error(errorMessage(e, t)),
    });

  return (
    <Sheet open={!!b} onOpenChange={(o) => !o && onClose()}>
      <SheetContent className="w-full gap-0 overflow-y-auto data-[side=right]:w-full data-[side=right]:sm:max-w-md">
        <SheetHeader className="pb-4">
          <SheetTitle className="flex items-center gap-2 pr-8 text-xl font-medium">
            {b && <ColorDot color={b.color} className="size-3" />}
            {b?.name}
          </SheetTitle>
          <SheetDescription>
            {b?.is_default
              ? t("contacts.books.defaultHint")
              : b && t("contacts.count", { count: b.count })}
          </SheetDescription>
        </SheetHeader>
        {b && (
          <div className="grid gap-6 px-6 pb-8">
            {!canEdit && (
              <p className="text-sm text-muted-foreground">
                {t("contacts.books.familyOnlyAdmins")}
              </p>
            )}
            <form
              className="grid gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                if (name.trim() && name !== b.name) save({ id: b.id, name });
              }}
            >
              <Label htmlFor={`${ids}-name`}>{t("contacts.books.name")}</Label>
              <div className="flex gap-2">
                <Input
                  id={`${ids}-name`}
                  value={name}
                  disabled={!canEdit}
                  onChange={(e) => setName(e.target.value)}
                  className="h-11 rounded-xl"
                />
                <Button
                  type="submit"
                  className="h-11 rounded-full px-5"
                  disabled={!canEdit || !name.trim() || name === b.name || update.isPending}
                >
                  {t("contacts.save")}
                </Button>
              </div>
            </form>
            {canEdit && (
              <ColorPicker value={b.color} onChange={(color) => save({ id: b.id, color })} />
            )}
            {canEdit && manager && !b.is_default && (
              <SpacePicker
                existing
                value={spaceWord(b.space_id)}
                onChange={(space) => save({ id: b.id, space })}
              />
            )}
            <AccessPicker
              value={b.agent_access as AgentAccess}
              disabled={!canEdit}
              onChange={(agent_access) => save({ id: b.id, agent_access })}
            />
            <Button
              variant="outline"
              className="h-11 w-fit rounded-full px-5"
              onClick={() => save({ id: b.id, hidden: !b.hidden })}
            >
              {b.hidden ? <Eye /> : <EyeOff />}
              {b.hidden ? t("contacts.books.show") : t("contacts.books.hide")}
            </Button>
            {canEdit && !b.is_default && (
              <Button
                variant="ghost"
                className="h-11 w-fit rounded-full px-5 text-destructive hover:text-destructive"
                onClick={() => setDeleting(true)}
              >
                <Trash2 />
                {t("contacts.books.delete")}
              </Button>
            )}
          </div>
        )}
        <DeleteBookDialog
          b={deleting ? b : null}
          onClose={() => {
            setDeleting(false);
            onClose();
          }}
        />
      </SheetContent>
    </Sheet>
  );
}

/** The books a contact can go to (not read-only), grouped Family / Mine. */
export function useWritableBooks(): AddressBook[] {
  return (useAddressBooks().data ?? []).filter((b) => !b.read_only);
}

/** Pick a writable address book, grouped Family / Mine. */
export function BookPicker({
  value,
  onChange,
  label,
  exclude,
}: {
  value: string;
  onChange: (id: string) => void;
  label?: string;
  exclude?: string;
}) {
  const { t } = useTranslation();
  const id = useId();
  const books = useWritableBooks().filter((b) => b.id !== exclude);
  const own = useOwnership();
  const groups = [
    { key: "mine", list: books.filter((b) => own(b.space_id) !== "family") },
    { key: "family", list: books.filter((b) => own(b.space_id) === "family") },
  ];
  return (
    <div className="grid content-start gap-2">
      <Label htmlFor={id}>{label ?? t("contacts.books.book")}</Label>
      <Select value={value} onValueChange={onChange}>
        <SelectTrigger id={id} className="w-full">
          <SelectValue placeholder={t("contacts.books.pick")} />
        </SelectTrigger>
        <SelectContent>
          {groups.map(
            (g) =>
              g.list.length > 0 && (
                <SelectGroup key={g.key}>
                  <SelectLabel>{t(`contacts.books.${g.key}`)}</SelectLabel>
                  {g.list.map((b) => (
                    <SelectItem key={b.id} value={b.id}>
                      <ColorDot color={b.color} />
                      {b.name}
                    </SelectItem>
                  ))}
                </SelectGroup>
              ),
          )}
        </SelectContent>
      </Select>
      <AddingTo space={books.find((b) => b.id === value)?.space_id ?? ""} />
    </div>
  );
}
