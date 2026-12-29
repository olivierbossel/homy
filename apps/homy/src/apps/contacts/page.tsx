import {
  type AddressBook,
  type Contact,
  indexLetter,
  useAddressBooks,
  useContact,
  useContacts,
  useCopyContact,
  useDeleteContact,
  useExportVcard,
  useImportVcard,
  useIsGuest,
  useMoveContact,
  useRecentItem,
  useSelectedSpaceIds,
  useUpdateContact,
} from "@homy/core";
import {
  Copy,
  Download,
  Expand,
  FolderInput,
  Merge,
  Pencil,
  Plus,
  RefreshCw,
  Search,
  Share2,
  Star,
  Trash2,
  Upload,
  Users,
  X,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ColorSquare } from "@/components/color-picker";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { PageHeader } from "@/components/page-bar";
import { saveVcard } from "@/components/share/contact";
import { openShare } from "@/components/share/store";
import { SpaceMark, useSpaceCard } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { callAction, mailAction } from "@/lib/contact-actions";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { cn } from "@/lib/utils";
import { Avatar } from "./avatar";
import { BookList, BookSettingsDialog, useBookActions, useWritableBooks } from "./books";
import { ContactCard } from "./card";
import { ContactForm } from "./editor";
import { DuplicatesDialog } from "./merge";
import { DeviceOffer, SyncDialog } from "./sync";

export { Avatar };

type Open = { id: string | null; edit: boolean } | null;

/** A contact goes as a card; its address book is what is shared in Homy or by link. */
const shareContact = (contact: Contact) => openShare({ name: contact.name, contact });

export function ContactsPage() {
  const { t } = useTranslation();
  const [q, setQ] = useState("");
  const [favorites, setFavorites] = useState(false);
  const [group, setGroup] = useState<string | null>(null);
  const [only, setOnly] = useState<string | null>(null);
  const [open, setOpen] = useState<Open>(null);
  const [deleting, setDeleting] = useState<Contact | null>(null);
  const [settings, setSettings] = useState<AddressBook | null>(null);
  /** The books picked first in the dialog that shares them by link; closed when null. */
  const guest = useIsGuest();
  const [dups, setDups] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [importInto, setImportInto] = useState<string | null>(null);
  const books = useAddressBooks().data ?? [];
  const writable = useWritableBooks();
  const bookActions = useBookActions();
  const list = useContacts({ q, favorite: favorites, bookId: only, group });
  const all = useContacts({ bookId: only });
  const importVcard = useImportVcard();
  const exportVcard = useExportVcard();
  const update = useUpdateContact();
  const del = useDeleteContact();
  const copy = useCopyContact();
  const move = useMoveContact();
  const searchField = useRef<HTMLInputElement>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  const card = useSpaceCard();
  const items = list.data ?? [];
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const bookOf = (c: Contact) => books.find((b) => b.id === c.address_book_id);
  const onlyBook = books.find((b) => b.id === only);
  const settingsBook = books.find((b) => b.id === settings?.id) ?? null;
  const shownSpaces = useSelectedSpaceIds();
  const manyBooks = books.filter((b) => !b.hidden && shownSpaces.has(b.space_id)).length > 1;
  const groups = useMemo(
    () => [...new Set((all.data ?? []).flatMap((c) => c.tags))].sort((a, b) => a.localeCompare(b)),
    [all.data],
  );

  // What a contact's context menu (right click, long press) offers.
  const contactActions = (c: Contact): ItemActions => {
    const book = bookOf(c);
    const canEdit = !book?.read_only;
    const others = writable.filter((b) => b.id !== c.address_book_id);
    const phone = c.phones[0]?.value;
    const email = c.emails[0]?.value;
    return [
      {
        label: t("itemMenu.open"),
        icon: Expand,
        onSelect: () => setOpen({ id: c.id, edit: false }),
      },
      canEdit && {
        label: t("contacts.edit"),
        icon: Pencil,
        onSelect: () => setOpen({ id: c.id, edit: true }),
      },
      !!phone && callAction(t, phone),
      !!email && mailAction(t, email),
      canEdit && {
        label: c.favorite ? t("contacts.unfavorite") : t("contacts.favorite"),
        icon: Star,
        onSelect: () => update.mutate({ id: c.id, favorite: !c.favorite }, { onError }),
      },
      { label: t("spaces.share"), icon: Share2, onSelect: () => shareContact(c) },
      card.action(book?.space_id),
      others.length > 0 && {
        label: t("contacts.copyTo"),
        icon: Copy,
        items: bookActions(others, (b) =>
          copy.mutate(
            { id: c.id, bookId: b.id },
            { onSuccess: () => toast.success(t("contacts.copiedTo", { book: b.name })), onError },
          ),
        ),
      },
      canEdit &&
        others.length > 0 && {
          label: t("contacts.moveTo"),
          icon: FolderInput,
          items: bookActions(others, (b) =>
            move.mutate(
              { id: c.id, bookId: b.id },
              { onSuccess: () => toast.success(t("contacts.moved", { book: b.name })), onError },
            ),
          ),
        },
      canEdit && { label: t("contacts.merge.find"), icon: Merge, onSelect: () => setDups(true) },
      canEdit && {
        label: t("contacts.delete"),
        icon: Trash2,
        destructive: true,
        separated: true,
        onSelect: () => setDeleting(c),
      },
    ];
  };

  // `?open=<id>` from the calendar, the assistant or elsewhere opens that contact.
  const linked = useOpenParam(
    "/contacts",
    undefined,
    {
      new: () => setOpen({ id: null, edit: true }),
    },
    { q: setQ },
  );
  useEffect(() => {
    if (linked) setOpen({ id: linked.id, edit: false });
  }, [linked]);

  const letters = useMemo(() => {
    const map = new Map<string, Contact[]>();
    for (const c of items) {
      const l = indexLetter(c.name);
      map.set(l, [...(map.get(l) ?? []), c]);
    }
    return [...map.entries()];
  }, [items]);

  const onImport = (file: File) =>
    importVcard.mutate(
      { file, filename: file.name, bookId: importInto ?? only ?? undefined },
      {
        onSuccess: (r) => toast.success(t("contacts.importDone", r)),
        onError,
        onSettled: () => setImportInto(null),
      },
    );
  const pickImport = (bookId: string | null) => {
    setImportInto(bookId);
    fileRef.current?.click();
  };
  const onExport = (b?: AddressBook) =>
    exportVcard.mutate(b?.id ?? only ?? undefined, {
      onSuccess: (text) =>
        saveVcard(text, `${(b ?? onlyBook)?.name ?? "homy-contacts"}.vcf`.replace(/[\\/]/g, "_")),
      onError,
    });

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <PageHeader
        title={t("nav.contacts")}
        subtitle={
          list.data && (
            <p className="mt-1 text-sm text-muted-foreground tabular-nums">
              {t("contacts.count", { count: items.length })}
            </p>
          )
        }
        place={[t("nav.contacts"), group, favorites && t("contacts.favorites"), onlyBook?.name]
          .filter(Boolean)
          .join(" · ")}
        main={{
          label: t("contacts.new"),
          shortLabel: t("contacts.newShort"),
          icon: Plus,
          onSelect: () => setOpen({ id: null, edit: true }),
        }}
        actions={[
          {
            label: t("contacts.import"),
            icon: Download,
            disabled: importVcard.isPending,
            onSelect: () => pickImport(null),
          },
          items.length > 0 && {
            label: t("contacts.export"),
            icon: Upload,
            disabled: exportVcard.isPending,
            onSelect: () => onExport(),
          },
          !guest && {
            label: t("spaces.share"),
            icon: Share2,
            onSelect: () =>
              openShare({
                name: t("contacts.links.title"),
                title: t("contacts.links.title"),
                lists: { app: "contacts", ids: only ? [only] : [] },
              }),
          },
          {
            label: t("contacts.sync.button"),
            icon: RefreshCw,
            onSelect: () => setSyncing(true),
          },
          {
            label: t("contacts.merge.find"),
            icon: Merge,
            separated: true,
            onSelect: () => setDups(true),
          },
        ]}
        search={{ value: q, onChange: setQ, label: t("contacts.search"), field: searchField }}
      >
        <input
          ref={fileRef}
          type="file"
          accept=".vcf,text/vcard,text/x-vcard"
          className="hidden"
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (f) onImport(f);
            e.target.value = "";
          }}
        />
      </PageHeader>

      <DeviceOffer />

      <div className="grid gap-(--gutter) lg:grid-cols-[1.7fr_1fr]">
        <div className="grid content-start gap-4">
          <div className="flex flex-wrap items-center gap-2">
            <div className="relative min-w-0 flex-1 basis-64">
              <Search className="pointer-events-none absolute top-1/2 left-4 size-4 -translate-y-1/2 text-muted-foreground" />
              <Input
                ref={searchField}
                value={q}
                onChange={(e) => setQ(e.target.value)}
                placeholder={t("contacts.search")}
                aria-label={t("contacts.search")}
                className="h-11 rounded-full bg-card pl-10"
              />
            </div>
            <Button
              variant={favorites ? "default" : "outline"}
              className="h-11 rounded-full px-4"
              aria-pressed={favorites}
              onClick={() => setFavorites(!favorites)}
            >
              <Star className={cn(favorites && "fill-current")} />
              {t("contacts.favorites")}
            </Button>
            {groups.length > 0 && (
              <Select
                value={group ?? "_all"}
                onValueChange={(v) => setGroup(v === "_all" ? null : v)}
              >
                <SelectTrigger
                  className="h-11 w-auto rounded-full"
                  aria-label={t("contacts.groups")}
                >
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="_all">{t("contacts.allGroups")}</SelectItem>
                  {groups.map((g) => (
                    <SelectItem key={g} value={g}>
                      {g}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            )}
          </div>
          {onlyBook && (
            <div className="flex">
              <span className="flex items-center gap-2 rounded-full bg-secondary py-1 pr-1 pl-3 text-sm">
                <ColorSquare color={onlyBook.color} />
                {t("contacts.books.onlyShown", { name: onlyBook.name })}
                <Button
                  variant="ghost"
                  size="icon"
                  data-compact
                  className="size-(--control-xs) rounded-full"
                  onClick={() => setOnly(null)}
                  aria-label={t("contacts.books.showAll")}
                >
                  <X />
                </Button>
              </span>
            </div>
          )}

          <section className="panel p-2 sm:p-4">
            {list.isLoading ? (
              <div className="grid gap-2 p-2">
                {[0, 1, 2].map((i) => (
                  <Skeleton key={i} className="h-14 rounded-row" />
                ))}
              </div>
            ) : items.length === 0 ? (
              <div className="flex items-start gap-4 p-4 sm:p-6">
                <span
                  className="tile size-12 shrink-0 [&_svg]:size-5"
                  style={tileStyle("contacts")}
                >
                  <Users strokeWidth={1.75} />
                </span>
                <p className="max-w-prose pt-1 text-sm text-muted-foreground">
                  {q.trim() ? t("contacts.noMatch", { q: q.trim() }) : t("contacts.empty")}
                </p>
              </div>
            ) : (
              <div className="grid gap-2" data-arrow-nav="rows">
                {letters.map(([letter, cs]) => (
                  <div key={letter}>
                    <h2 className="px-4 pt-2 pb-1 text-xs font-medium text-muted-foreground">
                      {letter}
                    </h2>
                    <ul className="grid">
                      {cs.map((c) => (
                        <ItemMenu key={c.id} actions={contactActions(c)}>
                          <li className="group flex items-center gap-1 rounded-row pr-1 transition hover:bg-accent">
                            <ContactRow
                              c={c}
                              book={manyBooks ? bookOf(c) : undefined}
                              spaceId={bookOf(c)?.space_id}
                              onOpen={() => setOpen({ id: c.id, edit: false })}
                            />
                            <ItemMenuButton
                              actions={contactActions(c)}
                              label={`${t("contacts.more")}: ${c.name}`}
                              className="size-(--control-sm) opacity-70 group-hover:opacity-100 focus-visible:opacity-100 pointer-coarse:opacity-100"
                            />
                          </li>
                        </ItemMenu>
                      ))}
                    </ul>
                  </div>
                ))}
              </div>
            )}
          </section>
        </div>

        <BookList
          only={only}
          onOnly={setOnly}
          onSettings={setSettings}
          onImport={(b) => pickImport(b.id)}
          onExport={onExport}
        />
      </div>

      <ContactDialog open={open} setOpen={setOpen} bookId={only} onShare={shareContact} />
      {card.dialog}
      <DuplicatesDialog open={dups} onClose={() => setDups(false)} />
      <SyncDialog open={syncing} onClose={() => setSyncing(false)} />
      <BookSettingsDialog b={settingsBook} onClose={() => setSettings(null)} />
      <Dialog open={!!deleting} onOpenChange={(o) => !o && setDeleting(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("contacts.deleteConfirm", { name: deleting?.name ?? "" })}</DialogTitle>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" className="rounded-full" onClick={() => setDeleting(null)}>
              {t("contacts.cancel")}
            </Button>
            <Button
              variant="destructive"
              className="rounded-full"
              disabled={del.isPending}
              onClick={() =>
                deleting && del.mutate(deleting.id, { onSuccess: () => setDeleting(null), onError })
              }
            >
              {t("contacts.delete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}

function ContactRow({
  c,
  book,
  spaceId,
  onOpen,
}: {
  c: Contact;
  /** The space of its address book. */
  spaceId?: string;
  /** Shown when several books are on screen. */
  book?: AddressBook;
  onOpen: () => void;
}) {
  const sub =
    [c.job_title, c.organization].filter(Boolean).join(" · ") ||
    c.emails[0]?.value ||
    c.phones[0]?.value ||
    "";
  return (
    <button
      type="button"
      onClick={onOpen}
      className="flex min-w-0 flex-1 items-center gap-3 rounded-row px-3 py-2.5 text-left"
    >
      <Avatar c={c} />
      <span className="grid min-w-0 flex-1">
        <span className="flex min-w-0 items-center gap-1.5 font-medium">
          <span className="truncate">{c.name}</span>
          <SpaceMark still spaceId={spaceId} />
        </span>
        {sub && <span className="truncate text-sm text-muted-foreground">{sub}</span>}
      </span>
      {c.favorite && <Star className="size-4 shrink-0 fill-current text-muted-foreground" />}
      {book && <ColorSquare color={book.color} className="size-2" />}
    </button>
  );
}

function ContactDialog({
  open,
  setOpen,
  bookId,
  onShare,
}: {
  open: Open;
  setOpen: (o: Open) => void;
  bookId: string | null;
  onShare: (c: Contact) => void;
}) {
  const { t } = useTranslation();
  const id = open?.id ?? null;
  const contact = useContact(id);
  const books = useAddressBooks().data;
  const c = id ? contact.data : undefined;
  useRecentItem(c && { kind: "contact", id: c.id, title: c.name, spaceId: c.space_id });
  const close = () => setOpen(null);
  const readOnly = !!c && !!books?.find((b) => b.id === c.address_book_id)?.read_only;

  return (
    <Dialog open={!!open} onOpenChange={(o) => !o && close()}>
      <DialogContent size="xl">
        {open?.edit ? (
          <>
            <DialogHeader>
              <DialogTitle className="pr-8 text-xl leading-tight font-medium">
                {c ? c.name : t("contacts.new")}
              </DialogTitle>
            </DialogHeader>
            {id && !c ? (
              <Skeleton className="h-64 rounded-2xl" />
            ) : (
              <ContactForm
                key={c?.id ?? "new"}
                contact={c}
                bookId={bookId}
                onDone={(saved) => (saved ? setOpen({ id: saved.id, edit: false }) : close())}
              />
            )}
          </>
        ) : !c ? (
          <div className="grid gap-4">
            <DialogTitle className="sr-only">…</DialogTitle>
            <Skeleton className="h-14 w-2/3 rounded-2xl" />
            <Skeleton className="h-40 rounded-2xl" />
          </div>
        ) : (
          <ContactCard
            c={c}
            canEdit={!readOnly}
            onEdit={() => setOpen({ id: c.id, edit: true })}
            onShare={() => onShare(c)}
            onOpen={(other) => setOpen({ id: other, edit: false })}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}
