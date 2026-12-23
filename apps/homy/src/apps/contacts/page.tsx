import {
  type Contact,
  formatDate,
  formatMoney,
  indexLetter,
  initials,
  NO_BIRTH_YEAR,
  useContact,
  useContactActivity,
  useContacts,
  useCreateContact,
  useDeleteContact,
  useExportVcard,
  useImportVcard,
  useUpdateContact,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import type { TFunction } from "i18next";
import {
  Building2,
  CalendarDays,
  Copy,
  Download,
  Expand,
  FileText,
  Loader2,
  Mail,
  MapPin,
  Pencil,
  Phone,
  Plus,
  Receipt,
  Repeat,
  Search,
  Star,
  Trash2,
  Upload,
  Users,
} from "lucide-react";
import { type ReactNode, useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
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
import { Skeleton } from "@/components/ui/skeleton";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { cn } from "@/lib/utils";

type Open = { id: string | null; edit: boolean } | null;

export function ContactsPage() {
  const { t } = useTranslation();
  const [q, setQ] = useState("");
  const [favorites, setFavorites] = useState(false);
  const [open, setOpen] = useState<Open>(null);
  const list = useContacts(q, favorites);
  const importVcard = useImportVcard();
  const exportVcard = useExportVcard();
  const fileRef = useRef<HTMLInputElement>(null);
  const items = list.data ?? [];
  const update = useUpdateContact();
  const del = useDeleteContact();
  const [deleting, setDeleting] = useState<Contact | null>(null);
  const onError = (e: unknown) => toast.error(errorMessage(e, t));

  // What a contact's context menu (right click, long press) offers.
  const contactActions = (c: Contact): ItemActions => [
    {
      label: t("itemMenu.open"),
      icon: Expand,
      onSelect: () => setOpen({ id: c.id, edit: false }),
    },
    { label: t("contacts.edit"), icon: Pencil, onSelect: () => setOpen({ id: c.id, edit: true }) },
    !!c.phones[0] && {
      label: t("contacts.call"),
      icon: Phone,
      onSelect: () => window.open(`tel:${c.phones[0]?.replace(/\s/g, "")}`, "_self"),
    },
    !!c.emails[0] && {
      label: t("contacts.email"),
      icon: Mail,
      onSelect: () => window.open(`mailto:${c.emails[0]}`, "_self"),
    },
    {
      label: c.favorite ? t("contacts.unfavorite") : t("contacts.favorite"),
      icon: Star,
      onSelect: () => update.mutate({ id: c.id, favorite: !c.favorite }, { onError }),
    },
    {
      label: t("contacts.delete"),
      icon: Trash2,
      destructive: true,
      separated: true,
      onSelect: () => setDeleting(c),
    },
  ];

  // `?open=<id>` from the calendar, the assistant or elsewhere opens that contact.
  const linked = useOpenParam("/contacts");
  useEffect(() => {
    if (linked) setOpen({ id: linked.id, edit: false });
  }, [linked]);

  const groups = useMemo(() => {
    const map = new Map<string, Contact[]>();
    for (const c of items) {
      const l = indexLetter(c.name);
      map.set(l, [...(map.get(l) ?? []), c]);
    }
    return [...map.entries()];
  }, [items]);

  const onImport = (file: File) =>
    importVcard.mutate(
      { file, filename: file.name },
      {
        onSuccess: (r) => toast.success(t("contacts.importDone", r)),
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );

  const onExport = () =>
    exportVcard.mutate(undefined, {
      onSuccess: (text) => {
        const url = URL.createObjectURL(new Blob([text], { type: "text/vcard" }));
        const a = document.createElement("a");
        a.href = url;
        a.download = "homy-contacts.vcf";
        a.click();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
      },
      onError: (e) => toast.error(errorMessage(e, t)),
    });

  return (
    <div className="grid gap-4">
      <header className="flex items-end justify-between gap-4 px-2 pt-4 pb-2 lg:pt-10">
        <h1 className="min-w-0 text-4xl font-light tracking-tight">{t("nav.contacts")}</h1>
        <div className="flex shrink-0 gap-2">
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
          <Button
            variant="outline"
            className="h-11 rounded-full max-md:w-11 max-md:px-0 md:px-5"
            onClick={() => fileRef.current?.click()}
            disabled={importVcard.isPending}
            aria-label={t("contacts.import")}
          >
            {importVcard.isPending ? <Loader2 className="animate-spin" /> : <Upload />}
            <span className="max-md:sr-only">{t("contacts.import")}</span>
          </Button>
          {items.length > 0 && (
            <Button
              variant="outline"
              className="h-11 rounded-full max-md:w-11 max-md:px-0 md:px-5"
              onClick={onExport}
              disabled={exportVcard.isPending}
              aria-label={t("contacts.export")}
            >
              <Download />
              <span className="max-md:sr-only">{t("contacts.export")}</span>
            </Button>
          )}
          <Button
            className="h-11 rounded-full max-sm:w-11 max-sm:px-0 sm:px-5"
            onClick={() => setOpen({ id: null, edit: true })}
            aria-label={t("contacts.new")}
          >
            <Plus />
            <span className="max-sm:sr-only">{t("contacts.new")}</span>
          </Button>
        </div>
      </header>

      <div className="flex flex-wrap items-center gap-2">
        <div className="relative min-w-0 flex-1 basis-64">
          <Search className="pointer-events-none absolute top-1/2 left-4 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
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
      </div>

      <section className="panel p-2 sm:p-4">
        {list.isLoading ? (
          <div className="grid gap-2 p-2">
            {[0, 1, 2].map((i) => (
              <Skeleton key={i} className="h-14 rounded-2xl" />
            ))}
          </div>
        ) : items.length === 0 ? (
          <div className="flex items-start gap-4 p-4 sm:p-6">
            <span className="tile size-12 shrink-0 [&_svg]:size-5" style={tileStyle("contacts")}>
              <Users strokeWidth={1.75} />
            </span>
            <p className="max-w-prose pt-1 text-sm text-muted-foreground">
              {q.trim() ? t("contacts.noMatch", { q: q.trim() }) : t("contacts.empty")}
            </p>
          </div>
        ) : (
          <div className="grid gap-2">
            {groups.map(([letter, cs]) => (
              <div key={letter}>
                <h2 className="px-4 pt-2 pb-1 text-xs font-medium text-muted-foreground">
                  {letter}
                </h2>
                <ul className="grid lg:grid-cols-2">
                  {cs.map((c) => (
                    <ItemMenu key={c.id} actions={contactActions(c)}>
                      <li>
                        <ContactRow c={c} onOpen={() => setOpen({ id: c.id, edit: false })} />
                      </li>
                    </ItemMenu>
                  ))}
                </ul>
              </div>
            ))}
            <p className="px-4 pb-2 text-xs text-muted-foreground">
              {t("contacts.count", { count: items.length })}
            </p>
          </div>
        )}
      </section>

      <ContactSheet open={open} setOpen={setOpen} />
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

export function Avatar({
  c,
  size = "md",
}: {
  c: Pick<Contact, "name" | "kind">;
  size?: "md" | "lg";
}) {
  const cls = size === "lg" ? "size-14 text-lg [&_svg]:size-6" : "size-10 text-sm [&_svg]:size-4";
  return (
    <span
      className={cn("tile shrink-0 font-medium", cls)}
      style={tileStyle("contacts")}
      aria-hidden
    >
      {c.kind === "organization" ? <Building2 strokeWidth={1.75} /> : initials(c.name)}
    </span>
  );
}

function ContactRow({ c, onOpen }: { c: Contact; onOpen: () => void }) {
  const sub = c.organization || c.emails[0] || c.phones[0] || "";
  return (
    <button
      type="button"
      onClick={onOpen}
      className="flex w-full items-center gap-3 rounded-2xl px-3 py-2.5 text-left transition hover:bg-accent"
    >
      <Avatar c={c} />
      <span className="grid min-w-0 flex-1">
        <span className="truncate font-medium">{c.name}</span>
        {sub && <span className="truncate text-sm text-muted-foreground">{sub}</span>}
      </span>
      {c.favorite && <Star className="size-4 shrink-0 fill-current text-muted-foreground" />}
    </button>
  );
}

// ---------------------------------------------------------------- sheet

function nextBirthday(b: string, locale: string, t: TFunction) {
  const [y, m, d] = b.split("-").map(Number);
  const today = new Date();
  const thisYear = today.getFullYear();
  let next = new Date(thisYear, (m ?? 1) - 1, d ?? 1);
  if (next < new Date(thisYear, today.getMonth(), today.getDate())) next.setFullYear(thisYear + 1);
  // 29 February in a non-leap year.
  if (next.getMonth() !== (m ?? 1) - 1) next = new Date(next.getFullYear(), 1, 28);
  const date = next.toLocaleDateString(locale, { day: "numeric", month: "long" });
  const age = y && y !== NO_BIRTH_YEAR ? next.getFullYear() - y : null;
  return `${t("contacts.birthdayOn", { date })}${age ? ` · ${t("contacts.turns", { age })}` : ""}`;
}

function ContactSheet({ open, setOpen }: { open: Open; setOpen: (o: Open) => void }) {
  const { t, i18n } = useTranslation();
  const id = open?.id ?? null;
  const contact = useContact(id);
  const c = id ? contact.data : undefined;
  const close = () => setOpen(null);

  return (
    <Sheet open={!!open} onOpenChange={(o) => !o && close()}>
      <SheetContent className="w-full gap-0 overflow-y-auto data-[side=right]:w-full data-[side=right]:sm:max-w-xl">
        {open?.edit ? (
          <>
            <SheetHeader className="px-6 pt-6">
              <SheetTitle className="pr-8 text-xl font-medium">
                {c ? c.name : t("contacts.new")}
              </SheetTitle>
            </SheetHeader>
            {id && !c ? (
              <Skeleton className="mx-6 h-64 rounded-2xl" />
            ) : (
              <ContactForm
                contact={c}
                onDone={(saved) => (saved ? setOpen({ id: saved.id, edit: false }) : close())}
              />
            )}
          </>
        ) : !c ? (
          <div className="grid gap-4 p-6">
            <SheetTitle className="sr-only">…</SheetTitle>
            <Skeleton className="h-14 w-2/3 rounded-2xl" />
            <Skeleton className="h-40 rounded-2xl" />
          </div>
        ) : (
          <>
            <SheetHeader className="px-6 pt-6">
              <div className="flex items-center gap-4 pr-8">
                <Avatar c={c} size="lg" />
                <div className="grid min-w-0">
                  <SheetTitle className="truncate text-xl font-medium">{c.name}</SheetTitle>
                  <SheetDescription className="truncate">
                    {c.organization ||
                      (c.kind === "organization"
                        ? t("contacts.organization")
                        : t("contacts.person"))}
                  </SheetDescription>
                </div>
              </div>
            </SheetHeader>
            <div className="grid gap-6 px-6 pt-2 pb-8">
              <div className="flex flex-wrap gap-2">
                {c.phones[0] && (
                  <Button asChild variant="outline" className="h-11 rounded-full px-5">
                    <a href={`tel:${c.phones[0].replace(/\s/g, "")}`}>
                      <Phone />
                      {t("contacts.call")}
                    </a>
                  </Button>
                )}
                {c.emails[0] && (
                  <Button asChild variant="outline" className="h-11 rounded-full px-5">
                    <a href={`mailto:${c.emails[0]}`}>
                      <Mail />
                      {t("contacts.email")}
                    </a>
                  </Button>
                )}
                <Button
                  variant="outline"
                  className="h-11 rounded-full px-5"
                  onClick={() => setOpen({ id: c.id, edit: true })}
                >
                  <Pencil />
                  {t("contacts.edit")}
                </Button>
              </div>

              <dl className="grid gap-4 text-sm">
                {c.phones.length > 0 && (
                  <Detail icon={<Phone />} label={t("contacts.phones")}>
                    {c.phones.map((p) => (
                      <a
                        key={p}
                        href={`tel:${p.replace(/\s/g, "")}`}
                        className="block tabular-nums hover:underline"
                      >
                        {p}
                      </a>
                    ))}
                  </Detail>
                )}
                {c.emails.length > 0 && (
                  <Detail icon={<Mail />} label={t("contacts.emails")}>
                    {c.emails.map((e) => (
                      <a key={e} href={`mailto:${e}`} className="block break-all hover:underline">
                        {e}
                      </a>
                    ))}
                  </Detail>
                )}
                {c.address && (
                  <Detail icon={<MapPin />} label={t("contacts.address")}>
                    <span className="whitespace-pre-line">{c.address}</span>
                    <button
                      type="button"
                      className="mt-1 inline-flex items-center gap-1 text-muted-foreground hover:text-foreground"
                      onClick={async () => {
                        await navigator.clipboard.writeText(c.address);
                        toast.success(t("contacts.copied"));
                      }}
                    >
                      <Copy className="size-3.5" />
                      {t("contacts.copyAddress")}
                    </button>
                  </Detail>
                )}
                {c.birthday && (
                  <Detail icon={<CalendarDays />} label={t("contacts.birthday")}>
                    {nextBirthday(c.birthday, i18n.language, t)}
                  </Detail>
                )}
                {c.notes && (
                  <Detail icon={<FileText />} label={t("contacts.notes")}>
                    <span className="whitespace-pre-line">{c.notes}</span>
                  </Detail>
                )}
                {c.tags.length > 0 && (
                  <div className="flex flex-wrap gap-1.5">
                    {c.tags.map((tag) => (
                      <span key={tag} className="rounded-full bg-secondary px-3 py-1 text-xs">
                        {tag}
                      </span>
                    ))}
                  </div>
                )}
              </dl>

              <Activity id={c.id} />
            </div>
          </>
        )}
      </SheetContent>
    </Sheet>
  );
}

function Detail({
  icon,
  label,
  children,
}: {
  icon: ReactNode;
  label: string;
  children: ReactNode;
}) {
  return (
    <div className="flex gap-3">
      <span className="pt-0.5 text-muted-foreground [&_svg]:size-4">{icon}</span>
      <div className="grid min-w-0 flex-1 gap-0.5">
        <dt className="sr-only">{label}</dt>
        <dd className="grid gap-0.5">{children}</dd>
      </div>
    </div>
  );
}

function Activity({ id }: { id: string }) {
  const { t, i18n } = useTranslation();
  const a = useContactActivity(id).data;
  if (!a) return <Skeleton className="h-24 rounded-2xl" />;
  const paid = Object.entries(a.paid_last_year)
    .map(([cur, v]) => formatMoney(v, cur, i18n.language))
    .join(" + ");
  const empty =
    a.invoices.length + a.subscriptions.length + a.documents.length + a.events.length === 0;
  const loc = i18n.language;
  return (
    <section className="grid gap-4">
      <h3 className="text-base font-medium">{t("contacts.activity.title")}</h3>
      {empty && <p className="text-sm text-muted-foreground">{t("contacts.activity.none")}</p>}
      {a.events.length > 0 && (
        <Group icon={<CalendarDays />} title={t("contacts.activity.upcoming")} to="/calendar">
          {a.events.slice(0, 5).map((e) => (
            <Line
              key={e.id}
              left={e.title}
              right={formatDate(e.starts_at, loc)}
              sub={e.recurring ? t("calendar.repeat") : undefined}
            />
          ))}
        </Group>
      )}
      {a.invoices.length > 0 && (
        <Group
          icon={<Receipt />}
          title={t("contacts.activity.bills")}
          note={paid ? t("contacts.activity.paidYear", { amount: paid }) : undefined}
          to="/money/bills"
        >
          {a.invoices.slice(0, 5).map((i) => (
            <Line
              key={i.id}
              left={i.due_date ? formatDate(i.due_date, loc) : i.payee}
              sub={i.status === "paid" ? t("invoices.paid") : t("invoices.open")}
              right={formatMoney(i.amount_minor, i.currency, loc)}
            />
          ))}
        </Group>
      )}
      {a.subscriptions.length > 0 && (
        <Group icon={<Repeat />} title={t("contacts.activity.subscriptions")} to="/money/recurring">
          {a.subscriptions.map((s) => (
            <Line key={s.id} left={s.name} right={formatMoney(s.amount_minor, s.currency, loc)} />
          ))}
        </Group>
      )}
      {a.documents.length > 0 && (
        <Group icon={<FileText />} title={t("contacts.activity.documents")} to="/documents">
          {a.documents.slice(0, 5).map((d) => (
            <Line key={d.id} left={d.title} right={formatDate(d.doc_date ?? d.created_at, loc)} />
          ))}
        </Group>
      )}
    </section>
  );
}

function Group({
  icon,
  title,
  note,
  to,
  children,
}: {
  icon: ReactNode;
  title: string;
  note?: string;
  to: string;
  children: ReactNode;
}) {
  return (
    <div className="rounded-2xl bg-secondary/60 p-4">
      <Link
        to={to}
        className="mb-2 flex items-center gap-2 text-sm font-medium hover:underline [&_svg]:size-4"
      >
        {icon}
        {title}
      </Link>
      {note && <p className="mb-2 text-sm text-muted-foreground">{note}</p>}
      <ul className="grid gap-1.5 text-sm">{children}</ul>
    </div>
  );
}

function Line({ left, right, sub }: { left: string; right?: string; sub?: string }) {
  return (
    <li className="flex items-baseline justify-between gap-3">
      <span className="min-w-0 truncate">
        {left}
        {sub && <span className="text-muted-foreground"> · {sub}</span>}
      </span>
      {right && <span className="shrink-0 tabular-nums text-muted-foreground">{right}</span>}
    </li>
  );
}

// ---------------------------------------------------------------- form

function ContactForm({
  contact,
  onDone,
}: {
  contact: Contact | undefined;
  onDone: (saved: Contact | null) => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const create = useCreateContact();
  const update = useUpdateContact();
  const del = useDeleteContact();
  const [confirm, setConfirm] = useState(false);
  const [f, setF] = useState(() => ({
    kind: contact?.kind ?? "person",
    name: contact?.name ?? "",
    organization: contact?.organization ?? "",
    emails: (contact?.emails ?? []).join("\n"),
    phones: (contact?.phones ?? []).join("\n"),
    address: contact?.address ?? "",
    birthday: contact?.birthday ?? "",
    notes: contact?.notes ?? "",
    tags: (contact?.tags ?? []).join(", "),
    favorite: contact?.favorite ?? false,
  }));
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const lines = (s: string) =>
    s
      .split(/\n/)
      .map((x) => x.trim())
      .filter(Boolean);

  const submit = () => {
    if (!f.name.trim()) {
      toast.error(t("validation.required"));
      return;
    }
    const body = {
      kind: f.kind,
      name: f.name,
      organization: f.kind === "organization" ? "" : f.organization,
      emails: lines(f.emails),
      phones: lines(f.phones),
      address: f.address,
      birthday: f.birthday || null,
      notes: f.notes,
      tags: f.tags
        .split(",")
        .map((x) => x.trim())
        .filter(Boolean),
      favorite: f.favorite,
    };
    if (contact) update.mutate({ id: contact.id, ...body }, { onSuccess: onDone, onError });
    else create.mutate(body, { onSuccess: onDone, onError });
  };

  const field = (
    key: "name" | "organization" | "birthday",
    label: string,
    props: React.ComponentProps<"input"> = {},
  ) => (
    <div className="grid content-start gap-2">
      <Label htmlFor={`${ids}-${key}`}>{label}</Label>
      <Input
        id={`${ids}-${key}`}
        value={f[key]}
        onChange={(e) => setF({ ...f, [key]: e.target.value })}
        className="h-11 rounded-xl"
        {...props}
      />
    </div>
  );
  const area = (key: "emails" | "phones" | "address" | "notes", label: string, hint?: string) => (
    <div className="grid content-start gap-2">
      <Label htmlFor={`${ids}-${key}`}>{label}</Label>
      <Textarea
        id={`${ids}-${key}`}
        value={f[key]}
        onChange={(e) => setF({ ...f, [key]: e.target.value })}
        className="min-h-16 rounded-xl"
      />
      {hint && <p className="text-xs text-muted-foreground">{hint}</p>}
    </div>
  );
  const busy = create.isPending || update.isPending;

  return (
    <form
      className="grid gap-4 px-6 pt-2 pb-8 sm:grid-cols-2"
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <div className="grid content-start gap-2">
        <Label htmlFor={`${ids}-kind`}>{t("contacts.kind")}</Label>
        <Select value={f.kind} onValueChange={(v) => setF({ ...f, kind: v })}>
          <SelectTrigger id={`${ids}-kind`} className="w-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="person">{t("contacts.person")}</SelectItem>
            <SelectItem value="organization">{t("contacts.organization")}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div className="flex items-end gap-2 pb-3">
        <Checkbox
          id={`${ids}-fav`}
          checked={f.favorite}
          onCheckedChange={(c) => setF({ ...f, favorite: c === true })}
        />
        <Label htmlFor={`${ids}-fav`}>{t("contacts.favorite")}</Label>
      </div>
      <div className="sm:col-span-2">
        {field("name", t("contacts.name"), { autoFocus: !contact })}
      </div>
      {f.kind === "person" && field("organization", t("contacts.organizationField"))}
      {f.kind === "person" && field("birthday", t("contacts.birthday"), { type: "date" })}
      {area("phones", t("contacts.phones"), t("contacts.onePerLine"))}
      {area("emails", t("contacts.emails"), t("contacts.onePerLine"))}
      <div className="sm:col-span-2">{area("address", t("contacts.address"))}</div>
      <div className="grid content-start gap-2 sm:col-span-2">
        <Label htmlFor={`${ids}-tags`}>{t("contacts.tags")}</Label>
        <Input
          id={`${ids}-tags`}
          value={f.tags}
          onChange={(e) => setF({ ...f, tags: e.target.value })}
          className="h-11 rounded-xl"
        />
        <p className="text-xs text-muted-foreground">{t("contacts.tagsHint")}</p>
      </div>
      <div className="sm:col-span-2">{area("notes", t("contacts.notes"))}</div>
      <div className="flex flex-wrap gap-2 sm:col-span-2">
        <Button type="submit" className="h-11 rounded-full px-6" disabled={busy}>
          {busy && <Loader2 className="animate-spin" />}
          {contact ? t("contacts.save") : t("contacts.create")}
        </Button>
        <Button
          type="button"
          variant="ghost"
          className="h-11 rounded-full px-5"
          onClick={() => onDone(contact ?? null)}
        >
          {t("contacts.cancel")}
        </Button>
        {contact && (
          <Button
            type="button"
            variant="ghost"
            className="ml-auto h-11 rounded-full px-5 text-destructive hover:text-destructive"
            onClick={() => setConfirm(true)}
          >
            <Trash2 />
            {t("contacts.delete")}
          </Button>
        )}
      </div>

      <Dialog open={confirm} onOpenChange={setConfirm}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("contacts.deleteConfirm", { name: contact?.name ?? "" })}</DialogTitle>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" className="rounded-full" onClick={() => setConfirm(false)}>
              {t("contacts.cancel")}
            </Button>
            <Button
              variant="destructive"
              className="rounded-full"
              disabled={del.isPending}
              onClick={() =>
                contact &&
                del.mutate(contact.id, {
                  onSuccess: () => {
                    setConfirm(false);
                    onDone(null);
                  },
                  onError,
                })
              }
            >
              {t("contacts.delete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </form>
  );
}
