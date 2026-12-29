import {
  addressLines,
  type Contact,
  formatDate,
  formatMoney,
  NO_BIRTH_YEAR,
  profileUrl,
  type SharedContact,
  useAddressBooks,
  useContactActivity,
  useMembers,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import type { TFunction } from "i18next";
import {
  AtSign,
  CalendarDays,
  Copy,
  FileText,
  Globe,
  Heart,
  Home,
  Mail,
  Map as MapIcon,
  MapPin,
  MessageSquare,
  Pencil,
  Phone,
  Receipt,
  Repeat,
  Share2,
  Star,
  Tag,
  Users,
} from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ColorSquare } from "@/components/color-picker";
import { SpaceMark } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { DialogBody, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import { Avatar } from "./avatar";
import { useLabelText } from "./editor";

const tel = (v: string) => `tel:${v.replace(/[^\d+*#]/g, "")}`;

function yearlessDate(d: string, locale: string) {
  const [y, m, day] = d.split("-").map(Number);
  const date = new Date(y === NO_BIRTH_YEAR ? 2000 : (y ?? 2000), (m ?? 1) - 1, day ?? 1);
  return date.toLocaleDateString(
    locale,
    y === NO_BIRTH_YEAR
      ? { day: "numeric", month: "long" }
      : { day: "numeric", month: "long", year: "numeric" },
  );
}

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

/** What describes a contact: the same for a member and for a visitor with a link. */
type Facts = Omit<SharedContact, "address_book_id" | "photo_etag">;

/** A contact's nickname and what they do, on one line. */
export function contactSubtitle(
  c: Pick<Facts, "nickname" | "job_title" | "department" | "organization">,
) {
  return [
    c.nickname && `“${c.nickname}”`,
    [c.job_title, c.department, c.organization].filter(Boolean).join(" · "),
  ]
    .filter(Boolean)
    .join(" — ");
}

/** Every field of a contact, with links to call, write and find it on a map. */
export function ContactDetails({
  c,
  memberName,
  tags = [],
  onOpen,
}: {
  c: Facts;
  /** The household member it is. */
  memberName?: string;
  tags?: string[];
  /** Open another contact (a related person). */
  onOpen?: (id: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const label = useLabelText();
  const loc = i18n.language;
  const copy = async (text: string) => {
    await navigator.clipboard.writeText(text);
    toast.success(t("contacts.copied"));
  };
  const labelOf = (l: string | undefined) =>
    l ? <span className="text-xs text-muted-foreground">{label(l)}</span> : null;

  return (
    <dl className="grid gap-4 text-sm">
      {memberName && (
        <Detail icon={<Home />} label={t("contacts.member.label")}>
          <span>{t("contacts.member.is", { name: memberName })}</span>
        </Detail>
      )}
      {c.phones.length > 0 && (
        <Detail icon={<Phone />} label={t("contacts.phones")}>
          {c.phones.map((p) => (
            <span key={p.value} className="flex items-baseline gap-2">
              <a href={tel(p.value)} className="tabular-nums hover:underline">
                {p.value}
              </a>
              {labelOf(p.label)}
            </span>
          ))}
        </Detail>
      )}
      {c.emails.length > 0 && (
        <Detail icon={<Mail />} label={t("contacts.emails")}>
          {c.emails.map((e) => (
            <span key={e.value} className="flex items-baseline gap-2">
              <a href={`mailto:${e.value}`} className="break-all hover:underline">
                {e.value}
              </a>
              {labelOf(e.label)}
            </span>
          ))}
        </Detail>
      )}
      {c.addresses.map((a, i) => {
        const lines = addressLines(a);
        const text = lines.join("\n");
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: addresses have no id
          <Detail key={i} icon={<MapPin />} label={t("contacts.address.title")}>
            {labelOf(a.label)}
            <span className="whitespace-pre-line">{text}</span>
            <span className="mt-1 flex flex-wrap gap-3">
              <button
                type="button"
                className="inline-flex items-center gap-1 text-muted-foreground hover:text-foreground"
                onClick={() => copy(text)}
              >
                <Copy className="size-3.5" />
                {t("contacts.copyAddress")}
              </button>
              <a
                className="inline-flex items-center gap-1 text-muted-foreground hover:text-foreground"
                href={`https://www.openstreetmap.org/search?query=${encodeURIComponent(lines.join(", "))}`}
                target="_blank"
                rel="noreferrer"
              >
                <MapIcon className="size-3.5" />
                {t("contacts.openMap")}
              </a>
            </span>
          </Detail>
        );
      })}
      {c.urls.length > 0 && (
        <Detail icon={<Globe />} label={t("contacts.fields.urls")}>
          {c.urls.map((u) => (
            <span key={u.value} className="flex items-baseline gap-2">
              <a
                href={/^https?:/.test(u.value) ? u.value : `https://${u.value}`}
                target="_blank"
                rel="noreferrer"
                className="break-all hover:underline"
              >
                {u.value.replace(/^https?:\/\//, "")}
              </a>
              {labelOf(u.label)}
            </span>
          ))}
        </Detail>
      )}
      {c.profiles.length > 0 && (
        <Detail icon={<AtSign />} label={t("contacts.fields.profiles")}>
          {c.profiles.map((p) => {
            const url = profileUrl(p);
            return (
              <span key={`${p.service}:${p.value}`} className="flex items-baseline gap-2">
                {url ? (
                  <a href={url} target="_blank" rel="noreferrer" className="hover:underline">
                    {p.value}
                  </a>
                ) : (
                  <span>{p.value}</span>
                )}
                <span className="text-xs text-muted-foreground">
                  {t(`contacts.services.${p.service}`, { defaultValue: p.service })}
                </span>
              </span>
            );
          })}
        </Detail>
      )}
      {c.birthday && (
        <Detail icon={<CalendarDays />} label={t("contacts.birthday")}>
          {nextBirthday(c.birthday, loc, t)}
        </Detail>
      )}
      {c.dates.length > 0 && (
        <Detail icon={<Heart />} label={t("contacts.fields.dates")}>
          {c.dates.map((d) => (
            <span key={`${d.label}${d.date}`} className="flex items-baseline gap-2">
              {yearlessDate(d.date, loc)}
              {labelOf(d.label)}
            </span>
          ))}
        </Detail>
      )}
      {c.related.length > 0 && (
        <Detail icon={<Users />} label={t("contacts.fields.related")}>
          {c.related.map((r) => (
            <span key={r.name} className="flex items-baseline gap-2">
              {r.contact_id && onOpen ? (
                <button
                  type="button"
                  className="hover:underline"
                  onClick={() => r.contact_id && onOpen(r.contact_id)}
                >
                  {r.name}
                </button>
              ) : (
                r.name
              )}
              {labelOf(r.label)}
            </span>
          ))}
        </Detail>
      )}
      {c.notes && (
        <Detail icon={<FileText />} label={t("contacts.notes")}>
          <span className="whitespace-pre-line">{c.notes}</span>
        </Detail>
      )}
      {tags.length > 0 && (
        <Detail icon={<Tag />} label={t("contacts.groups")}>
          <span className="flex flex-wrap gap-1.5">
            {tags.map((tag) => (
              <span key={tag} className="rounded-full bg-secondary px-3 py-1 text-xs">
                {tag}
              </span>
            ))}
          </span>
        </Detail>
      )}
    </dl>
  );
}

/** A contact's details: photo, quick actions, every field, and what mentions it. */
export function ContactCard({
  c,
  onEdit,
  onShare,
  onOpen,
  canEdit,
}: {
  c: Contact;
  onEdit: () => void;
  onShare: () => void;
  /** Open another contact (a related person). */
  onOpen: (id: string) => void;
  canEdit: boolean;
}) {
  const { t } = useTranslation();
  const book = useAddressBooks().data?.find((b) => b.id === c.address_book_id);
  const member = useMembers().data?.find((m) => m.user_id === c.user_id);
  const subtitle = contactSubtitle(c);
  const phone = c.phones[0]?.value;
  const email = c.emails[0]?.value;
  return (
    <>
      <DialogHeader>
        <div className="flex items-center gap-4 pr-8">
          <Avatar c={c} size="lg" />
          <div className="grid min-w-0">
            <DialogTitle className="flex items-center gap-2 text-xl font-medium">
              <span className="truncate">{c.name}</span>
              {c.favorite && (
                <Star
                  className="size-4 shrink-0 fill-current text-muted-foreground"
                  aria-label={t("contacts.favorite")}
                />
              )}
            </DialogTitle>
            <DialogDescription className="truncate">
              {subtitle ||
                (c.kind === "organization" ? t("contacts.organization") : t("contacts.person"))}
            </DialogDescription>
            {book && (
              <span className="mt-1 flex items-center gap-1.5 text-xs text-muted-foreground">
                <ColorSquare color={book.color} className="size-2" />
                {book.name}
                {book.read_only && ` · ${t("contacts.books.readOnly")}`}
                <SpaceMark spaceId={book.space_id} name className="ml-1" />
              </span>
            )}
          </div>
        </div>
      </DialogHeader>
      <DialogBody>
        <div className="flex flex-wrap gap-2">
          {phone && (
            <Button asChild variant="outline" className="h-11 rounded-full px-5">
              <a href={tel(phone)}>
                <Phone />
                {t("contacts.call")}
              </a>
            </Button>
          )}
          {phone && (
            <Button asChild variant="outline" className="h-11 rounded-full px-5">
              <a href={`sms:${phone.replace(/[^\d+]/g, "")}`}>
                <MessageSquare />
                {t("contacts.message")}
              </a>
            </Button>
          )}
          {email && (
            <Button asChild variant="outline" className="h-11 rounded-full px-5">
              <a href={`mailto:${email}`}>
                <Mail />
                {t("contacts.email")}
              </a>
            </Button>
          )}
          <Button variant="outline" className="h-11 rounded-full px-5" onClick={onShare}>
            <Share2 />
            {t("contacts.share.action")}
          </Button>
          {canEdit && (
            <Button variant="outline" className="h-11 rounded-full px-5" onClick={onEdit}>
              <Pencil />
              {t("contacts.edit")}
            </Button>
          )}
        </div>

        <ContactDetails c={c} memberName={member?.name} tags={c.tags} onOpen={onOpen} />

        <Activity id={c.id} />
      </DialogBody>
    </>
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
