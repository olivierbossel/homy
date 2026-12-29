import {
  CONTACT_LABELS,
  type Contact,
  type ContactDate,
  type ContactProfile,
  type Labeled,
  labelKey,
  type NewContact,
  type PostalAddress,
  PROFILE_SERVICES,
  type Related,
  type SharedContact,
  useContacts,
  useCreateContact,
  useDefaultSpace,
  useDeleteContact,
  useDeleteContactPhoto,
  useMembers,
  useOwnership,
  useSetContactPhoto,
  useUpdateContact,
} from "@homy/core";
import { Camera, ChevronDown, Loader2, Plus, Trash2, X } from "lucide-react";
import { type ReactNode, useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { MemberItem } from "@/components/person";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label, Legend } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { Avatar } from "./avatar";
import { BookPicker, useWritableBooks } from "./books";

type ListKey = keyof typeof CONTACT_LABELS;

/** The text of a label: a translated well-known one, or what the member typed. */
export function useLabelText() {
  const { t } = useTranslation();
  return (label: string) => {
    const k = labelKey(label);
    return k ? t(`contacts.labels.${k}`) : label;
  };
}

const PREFIX = /^(dr|dre|prof|me|mme|mr|mrs|ms|m)\.?$/i;

/** Names for the form: a contact saved with a display name only is split into parts. */
function nameParts(c: Editable | undefined) {
  const p = {
    prefix: c?.prefix ?? "",
    given_name: c?.given_name ?? "",
    middle_name: c?.middle_name ?? "",
    family_name: c?.family_name ?? "",
    suffix: c?.suffix ?? "",
  };
  if (c && c.kind === "person" && !Object.values(p).some(Boolean)) {
    const words = c.name.trim().split(/\s+/);
    if (words.length > 1 && PREFIX.test(words[0] ?? "")) p.prefix = words.shift() ?? "";
    p.family_name = words.length > 1 ? (words.pop() ?? "") : "";
    p.given_name = words.join(" ");
  }
  return p;
}

/** What the form edits: a member's contact, or a visitor's, which has less. */
type Editable = Omit<SharedContact, "address_book_id"> &
  Partial<Pick<Contact, "tags" | "favorite" | "user_id">>;

export type Form = Omit<NewContact, "address_book_id" | "space"> & {
  kind: string;
  emails: Labeled[];
  phones: Labeled[];
  urls: Labeled[];
  addresses: PostalAddress[];
  profiles: ContactProfile[];
  related: Related[];
  dates: ContactDate[];
  tags: string[];
};

function initial(c: Editable | undefined): Form {
  return {
    kind: c?.kind ?? "person",
    name: c?.kind === "organization" ? c.name : "",
    ...nameParts(c),
    nickname: c?.nickname ?? "",
    phonetic_given: c?.phonetic_given ?? "",
    phonetic_family: c?.phonetic_family ?? "",
    organization: c?.organization ?? "",
    department: c?.department ?? "",
    job_title: c?.job_title ?? "",
    emails: c?.emails ?? [],
    phones: c?.phones ?? [],
    urls: c?.urls ?? [],
    addresses: c?.addresses ?? [],
    profiles: c?.profiles ?? [],
    related: c?.related ?? [],
    dates: c?.dates ?? [],
    birthday: c?.birthday ?? null,
    notes: c?.notes ?? "",
    tags: c?.tags ?? [],
    favorite: c?.favorite ?? false,
    user_id: c?.user_id ?? null,
  };
}

type SetField = <K extends keyof Form>(k: K, v: Form[K]) => void;

/** A member's contact: its book, and what the household keeps about it. */
export function ContactForm({
  contact,
  bookId,
  onDone,
}: {
  contact: Contact | undefined;
  /** The book a new contact goes to first (the one the list shows alone). */
  bookId: string | null;
  onDone: (saved: Contact | null) => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const create = useCreateContact();
  const update = useUpdateContact();
  const del = useDeleteContact();
  const setPhoto = useSetContactPhoto();
  const delPhoto = useDeleteContactPhoto();
  const writable = useWritableBooks();
  const own = useOwnership();
  const [book, setBook] = useState("");
  const space = useDefaultSpace();

  // New contacts go to the book shown alone, else the default book of the space new items go to.
  useEffect(() => {
    if (contact || book || !writable.length) return;
    const pick =
      writable.find((b) => b.id === bookId) ??
      writable.find((b) => b.is_default && (b.space_id === space || own(b.space_id) === space)) ??
      writable[0];
    if (pick) setBook(pick.id);
  }, [contact, book, bookId, writable, own, space]);

  return (
    <ContactFields
      contact={contact}
      photoId={contact?.id}
      beside={(f, set) =>
        !contact ? (
          <BookPicker value={book} onChange={setBook} />
        ) : (
          <div className="flex items-end gap-2 pb-3">
            <Checkbox
              id={`${ids}-fav`}
              checked={!!f.favorite}
              onCheckedChange={(c) => set("favorite", c === true)}
            />
            <Label variant="choice" htmlFor={`${ids}-fav`}>
              {t("contacts.favorite")}
            </Label>
          </div>
        )
      }
      household={(f, set) => (
        <div className="grid gap-4 sm:grid-cols-2">
          <MemberField
            value={f.user_id ?? null}
            onChange={(v) => set("user_id", v)}
            contact={contact}
            bookId={contact?.address_book_id ?? book}
          />
          <TagsField value={f.tags} onChange={(v) => set("tags", v)} />
        </div>
      )}
      onSave={async (body, photo) => {
        let saved = contact
          ? await update.mutateAsync({ id: contact.id, ...body })
          : await create.mutateAsync({ ...body, address_book_id: book || null });
        if (photo === "remove") {
          if (saved.photo_etag) saved = await delPhoto.mutateAsync(saved.id);
        } else if (photo) saved = await setPhoto.mutateAsync({ id: saved.id, file: photo });
        onDone(saved);
      }}
      onDelete={async () => {
        if (contact) await del.mutateAsync(contact.id);
        onDone(null);
      }}
      onCancel={() => onDone(contact ?? null)}
    />
  );
}

/** The household member a contact is. */
function MemberField({
  value,
  onChange,
  contact,
  bookId,
}: {
  value: string | null;
  onChange: (v: string | null) => void;
  contact: Contact | undefined;
  bookId: string;
}) {
  const { t } = useTranslation();
  const id = useId();
  const members = useMembers().data ?? [];
  // Members already linked to another contact of this book.
  const taken = new Set(
    (useContacts({ bookId: bookId || undefined }).data ?? [])
      .filter((c) => c.user_id && c.id !== contact?.id)
      .map((c) => c.user_id),
  );
  return (
    <div className="grid content-start gap-2">
      <Label htmlFor={id}>{t("contacts.member.label")}</Label>
      <Select value={value ?? "none"} onValueChange={(v) => onChange(v === "none" ? null : v)}>
        <SelectTrigger id={id} className="w-full min-w-0">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="none">{t("contacts.member.none")}</SelectItem>
          {members.map((m) => (
            <MemberItem
              key={m.user_id}
              userId={m.user_id}
              name={m.name}
              disabled={taken.has(m.user_id) && m.user_id !== value}
            />
          ))}
        </SelectContent>
      </Select>
      <p className="text-xs text-muted-foreground">{t("contacts.member.hint")}</p>
    </div>
  );
}

/** The fields of a contact, for a member or a visitor: what is saved, and how, is the caller's. */
export function ContactFields({
  contact,
  photoId,
  photoUrl,
  notes = true,
  beside,
  household,
  onSave,
  onDelete,
  onCancel,
}: {
  contact: Editable | undefined;
  /** The contact whose photo a member sees. */
  photoId?: string;
  /** The photo of a visitor's contact. */
  photoUrl?: string;
  /** Without them, the contact's notes stay as they are and the form doesn't say so. */
  notes?: boolean;
  /** Next to the kind: the book of a new contact, for instance. */
  beside?: (f: Form, set: SetField) => ReactNode;
  /** What only the household sees. */
  household?: (f: Form, set: SetField) => ReactNode;
  /** `photo`: a new one, or that the current one goes. What it throws is shown. */
  onSave: (body: Form, photo: File | "remove" | null) => Promise<void>;
  onDelete: () => Promise<void>;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [f, setF] = useState<Form>(() => initial(contact));
  const [more, setMore] = useState(
    () => !!(contact?.prefix || contact?.middle_name || contact?.suffix || contact?.nickname),
  );
  const [photo, setPhotoFile] = useState<File | null>(null);
  const [dropPhoto, setDropPhoto] = useState(false);
  const preview = useMemo(() => (photo ? URL.createObjectURL(photo) : undefined), [photo]);
  useEffect(
    () => () => {
      if (preview) URL.revokeObjectURL(preview);
    },
    [preview],
  );
  const fileRef = useRef<HTMLInputElement>(null);
  const set: SetField = (k, v) => setF((x) => ({ ...x, [k]: v }));

  const submit = async () => {
    const person = f.kind === "person";
    const named = person
      ? [f.prefix, f.given_name, f.middle_name, f.family_name, f.suffix, f.organization].some((s) =>
          s?.trim(),
        )
      : !!f.name?.trim();
    if (!named) {
      toast.error(t("contacts.nameRequired"));
      return;
    }
    const body = {
      ...f,
      // People's display name is built from their name parts.
      name: person ? "" : (f.name ?? ""),
      organization: person ? f.organization : "",
      emails: f.emails.filter((x) => x.value.trim()),
      phones: f.phones.filter((x) => x.value.trim()),
      urls: f.urls.filter((x) => x.value.trim()),
      profiles: f.profiles.filter((x) => x.value.trim()),
      related: f.related.filter((x) => x.name.trim()),
      birthday: f.birthday || null,
    };
    setBusy(true);
    try {
      await onSave(body, photo ?? (dropPhoto ? "remove" : null));
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setBusy(false);
    }
  };

  const text = (
    key: keyof Form,
    label: string,
    props: React.ComponentProps<"input"> = {},
  ): ReactNode => (
    <div className="grid content-start gap-2">
      <Label htmlFor={`${ids}-${key}`}>{label}</Label>
      <Input
        id={`${ids}-${key}`}
        value={(f[key] as string | null) ?? ""}
        onChange={(e) => set(key, e.target.value as never)}
        className="h-11 rounded-xl"
        {...props}
      />
    </div>
  );

  return (
    <>
      <DialogBody>
        <form
          id={`${ids}-form`}
          className="grid gap-6"
          onSubmit={(e) => {
            e.preventDefault();
            void submit();
          }}
        >
          {/* Photo */}
          <div className="flex items-center gap-4">
            <Avatar
              c={{
                id: photoId,
                name:
                  f.kind === "person"
                    ? [f.given_name, f.family_name].filter(Boolean).join(" ") || "?"
                    : f.name || "?",
                kind: f.kind,
                photo_etag: dropPhoto ? null : contact?.photo_etag,
              }}
              size="xl"
              preview={preview ?? (dropPhoto ? undefined : photoUrl)}
            />
            <div className="flex flex-wrap gap-2">
              <input
                ref={fileRef}
                type="file"
                accept="image/*,.heic,.heif"
                className="hidden"
                onChange={(e) => {
                  const file = e.target.files?.[0];
                  if (file) {
                    setPhotoFile(file);
                    setDropPhoto(false);
                  }
                  e.target.value = "";
                }}
              />
              <Button
                type="button"
                variant="outline"
                className="h-(--control-sm) rounded-full px-4"
                onClick={() => fileRef.current?.click()}
              >
                <Camera />
                {contact?.photo_etag || photo
                  ? t("contacts.photo.change")
                  : t("contacts.photo.add")}
              </Button>
              {(photo || (contact?.photo_etag && !dropPhoto)) && (
                <Button
                  type="button"
                  variant="destructive-ghost"
                  className="h-(--control-sm) rounded-full px-4"
                  onClick={() => {
                    setPhotoFile(null);
                    setDropPhoto(true);
                  }}
                >
                  <X />
                  {t("contacts.photo.remove")}
                </Button>
              )}
              <p className="w-full text-xs text-muted-foreground">{t("contacts.photo.hint")}</p>
            </div>
          </div>

          <div className="grid gap-4 sm:grid-cols-2">
            <div className="grid content-start gap-2">
              <Label htmlFor={`${ids}-kind`}>{t("contacts.kind")}</Label>
              <Select value={f.kind} onValueChange={(v) => set("kind", v)}>
                <SelectTrigger id={`${ids}-kind`} className="w-full min-w-0">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="person">{t("contacts.person")}</SelectItem>
                  <SelectItem value="organization">{t("contacts.organization")}</SelectItem>
                </SelectContent>
              </Select>
            </div>
            {beside?.(f, set)}

            {f.kind === "person" ? (
              <>
                {more && text("prefix", t("contacts.fields.prefix"))}
                {text("given_name", t("contacts.fields.given"), { autoFocus: !contact })}
                {more && text("middle_name", t("contacts.fields.middle"))}
                {text("family_name", t("contacts.fields.family"))}
                {more && text("suffix", t("contacts.fields.suffix"))}
                {more && text("nickname", t("contacts.fields.nickname"))}
                {more && text("phonetic_given", t("contacts.fields.phoneticGiven"))}
                {more && text("phonetic_family", t("contacts.fields.phoneticFamily"))}
                <button
                  type="button"
                  className="flex min-h-(--control-sm) items-center gap-1 text-sm text-muted-foreground hover:text-foreground sm:col-span-2"
                  aria-expanded={more}
                  onClick={() => setMore(!more)}
                >
                  <ChevronDown
                    className={cn("size-4 transition-transform", more && "rotate-180")}
                  />
                  {more ? t("contacts.fields.fewerNames") : t("contacts.fields.moreNames")}
                </button>
                {text("organization", t("contacts.organizationField"))}
                {text("job_title", t("contacts.fields.jobTitle"))}
                {text("department", t("contacts.fields.department"))}
              </>
            ) : (
              <>
                <div className="sm:col-span-2">
                  {text("name", t("contacts.name"), { autoFocus: !contact })}
                </div>
                {text("department", t("contacts.fields.department"))}
              </>
            )}
          </div>

          <LabeledRows
            title={t("contacts.phones")}
            kind="phones"
            items={f.phones}
            onChange={(v) => set("phones", v)}
            input={{ type: "tel", inputMode: "tel" }}
          />
          <LabeledRows
            title={t("contacts.emails")}
            kind="emails"
            items={f.emails}
            onChange={(v) => set("emails", v)}
            input={{ type: "email", inputMode: "email" }}
          />
          <AddressRows items={f.addresses} onChange={(v) => set("addresses", v)} />
          <LabeledRows
            title={t("contacts.fields.urls")}
            kind="urls"
            items={f.urls}
            onChange={(v) => set("urls", v)}
            input={{ type: "url", inputMode: "url", placeholder: "https://" }}
          />
          <ProfileRows items={f.profiles} onChange={(v) => set("profiles", v)} />

          <div className="grid gap-4 sm:grid-cols-2">
            {text("birthday", t("contacts.birthday"), { type: "date" })}
          </div>
          <DateRows items={f.dates} onChange={(v) => set("dates", v)} />
          <RelatedRows items={f.related} onChange={(v) => set("related", v)} />

          {household?.(f, set)}

          {notes && (
            <div className="grid content-start gap-2">
              <Label htmlFor={`${ids}-notes`}>{t("contacts.notes")}</Label>
              <Textarea
                id={`${ids}-notes`}
                value={f.notes ?? ""}
                onChange={(e) => set("notes", e.target.value)}
                className="min-h-20 rounded-xl"
              />
            </div>
          )}
        </form>
      </DialogBody>
      <DialogActions>
        {contact && (
          <Button
            type="button"
            variant="destructive-ghost"
            className="h-11 rounded-full px-4 mr-auto"
            onClick={() => setConfirm(true)}
          >
            <Trash2 />
            <span className="max-sm:sr-only">{t("contacts.delete")}</span>
          </Button>
        )}
        <Button type="button" variant="ghost" className="h-11 rounded-full px-5" onClick={onCancel}>
          {t("contacts.cancel")}
        </Button>
        <Button
          type="submit"
          form={`${ids}-form`}
          className="h-11 rounded-full px-6"
          disabled={busy}
        >
          {busy && <Loader2 className="animate-spin" />}
          {contact ? t("contacts.save") : t("contacts.create")}
        </Button>
      </DialogActions>

      <ConfirmDeleteContact
        name={confirm ? (contact?.name ?? "") : null}
        onClose={() => setConfirm(false)}
        onDelete={onDelete}
      />
    </>
  );
}

/** Asks before a contact is deleted; open while there is a `name`. */
export function ConfirmDeleteContact({
  name,
  onClose,
  onDelete,
}: {
  name: string | null;
  onClose: () => void;
  onDelete: () => Promise<void>;
}) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  return (
    <Dialog open={name !== null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("contacts.deleteConfirm", { name: name ?? "" })}</DialogTitle>
        </DialogHeader>
        <DialogFooter>
          <Button variant="ghost" className="rounded-full" onClick={onClose}>
            {t("contacts.cancel")}
          </Button>
          <Button
            variant="destructive"
            className="rounded-full"
            disabled={busy}
            onClick={async () => {
              setBusy(true);
              try {
                await onDelete();
                onClose();
              } catch (e) {
                toast.error(errorMessage(e, t));
              } finally {
                setBusy(false);
              }
            }}
          >
            {t("contacts.delete")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

// ---------------------------------------------------------------- rows

function Rows({
  title,
  count,
  onAdd,
  addLabel,
  children,
}: {
  title: string;
  count: number;
  onAdd: () => void;
  addLabel: string;
  children: ReactNode;
}) {
  return (
    <fieldset className="grid gap-2">
      <Legend>{title}</Legend>
      {count > 0 && <div className="grid gap-2">{children}</div>}
      <Button
        type="button"
        variant="ghost"
        className="h-(--control-sm) w-fit rounded-full px-4 text-muted-foreground"
        onClick={onAdd}
      >
        <Plus />
        {addLabel}
      </Button>
    </fieldset>
  );
}

function RemoveButton({ onClick, label }: { onClick: () => void; label: string }) {
  return (
    <Button
      type="button"
      variant="ghost"
      size="icon"
      className="size-11 shrink-0 rounded-full"
      onClick={onClick}
      aria-label={label}
    >
      <X />
    </Button>
  );
}

/** A label from the common ones, or one the member types. */
function LabelPicker({
  kind,
  value,
  onChange,
  ariaLabel,
}: {
  kind: ListKey;
  value: string;
  onChange: (v: string) => void;
  ariaLabel: string;
}) {
  const { t } = useTranslation();
  const text = useLabelText();
  const known = (CONTACT_LABELS[kind] as readonly string[]).includes(value) || value === "";
  const [custom, setCustom] = useState(!known);
  if (custom) {
    return (
      <div className="relative w-32 shrink-0 sm:w-36">
        <Input
          value={value}
          autoFocus={!value}
          onChange={(e) => onChange(e.target.value)}
          placeholder={t("contacts.labels.customPlaceholder")}
          aria-label={ariaLabel}
          className="h-11 rounded-xl pr-8"
        />
        <button
          type="button"
          className="absolute top-1/2 right-2 -translate-y-1/2 text-muted-foreground hover:text-foreground"
          aria-label={t("contacts.labels.pick")}
          onClick={() => {
            setCustom(false);
            onChange("");
          }}
        >
          <ChevronDown className="size-4" />
        </button>
      </div>
    );
  }
  return (
    <Select
      value={value || "_none"}
      onValueChange={(v) => {
        if (v === "_custom") {
          setCustom(true);
          onChange("");
        } else onChange(v === "_none" ? "" : v);
      }}
    >
      <SelectTrigger className="w-32 shrink-0 sm:w-36" aria-label={ariaLabel}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <SelectItem value="_none">{t("contacts.labels.none")}</SelectItem>
        {CONTACT_LABELS[kind].map((l) => (
          <SelectItem key={l} value={l}>
            {text(l)}
          </SelectItem>
        ))}
        <SelectItem value="_custom">{t("contacts.labels.custom")}</SelectItem>
      </SelectContent>
    </Select>
  );
}

function update<T>(list: T[], i: number, patch: Partial<T>): T[] {
  return list.map((x, j) => (j === i ? { ...x, ...patch } : x));
}

function LabeledRows({
  title,
  kind,
  items,
  onChange,
  input,
}: {
  title: string;
  kind: "phones" | "emails" | "urls";
  items: Labeled[];
  onChange: (v: Labeled[]) => void;
  input: React.ComponentProps<"input">;
}) {
  const { t } = useTranslation();
  return (
    <Rows
      title={title}
      count={items.length}
      addLabel={t(`contacts.add.${kind}`)}
      onAdd={() => onChange([...items, { label: kind === "phones" ? "mobile" : "", value: "" }])}
    >
      {items.map((x, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: rows have no id; order is their identity
        <div key={i} className="flex gap-2">
          <LabelPicker
            kind={kind}
            value={x.label ?? ""}
            onChange={(label) => onChange(update(items, i, { label }))}
            ariaLabel={`${title} ${i + 1}: ${t("contacts.labels.label")}`}
          />
          <Input
            value={x.value}
            autoFocus={!x.value && i === items.length - 1}
            onChange={(e) => onChange(update(items, i, { value: e.target.value }))}
            aria-label={`${title} ${i + 1}`}
            className="h-11 min-w-0 flex-1 rounded-xl"
            {...input}
          />
          <RemoveButton
            label={t("contacts.remove")}
            onClick={() => onChange(items.filter((_, j) => j !== i))}
          />
        </div>
      ))}
    </Rows>
  );
}

function AddressRows({
  items,
  onChange,
}: {
  items: PostalAddress[];
  onChange: (v: PostalAddress[]) => void;
}) {
  const { t } = useTranslation();
  const title = t("contacts.addresses");
  return (
    <Rows
      title={title}
      count={items.length}
      addLabel={t("contacts.add.addresses")}
      onAdd={() =>
        onChange([
          ...items,
          { label: "home", street: "", locality: "", region: "", postal_code: "", country: "" },
        ])
      }
    >
      {items.map((a, i) => {
        const field = (k: keyof PostalAddress, label: string, cls = "") => (
          <Input
            value={a[k] ?? ""}
            onChange={(e) => onChange(update(items, i, { [k]: e.target.value }))}
            placeholder={label}
            aria-label={`${title} ${i + 1}: ${label}`}
            className={`h-11 rounded-xl ${cls}`}
          />
        );
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: rows have no id; order is their identity
          <div key={i} className="flex gap-2 rounded-2xl bg-secondary/40 p-2">
            <LabelPicker
              kind="addresses"
              value={a.label ?? ""}
              onChange={(label) => onChange(update(items, i, { label }))}
              ariaLabel={`${title} ${i + 1}: ${t("contacts.labels.label")}`}
            />
            <div className="grid min-w-0 flex-1 grid-cols-[6rem_1fr] gap-2">
              <Textarea
                value={a.street ?? ""}
                onChange={(e) => onChange(update(items, i, { street: e.target.value }))}
                placeholder={t("contacts.address.street")}
                aria-label={`${title} ${i + 1}: ${t("contacts.address.street")}`}
                className="col-span-2 min-h-11 rounded-xl"
                rows={1}
              />
              {field("postal_code", t("contacts.address.postalCode"))}
              {field("locality", t("contacts.address.locality"))}
              {field("region", t("contacts.address.region"), "col-span-2 sm:col-span-1")}
              {field("country", t("contacts.address.country"), "col-span-2 sm:col-span-1")}
            </div>
            <RemoveButton
              label={t("contacts.remove")}
              onClick={() => onChange(items.filter((_, j) => j !== i))}
            />
          </div>
        );
      })}
    </Rows>
  );
}

function ProfileRows({
  items,
  onChange,
}: {
  items: ContactProfile[];
  onChange: (v: ContactProfile[]) => void;
}) {
  const { t } = useTranslation();
  const title = t("contacts.fields.profiles");
  return (
    <Rows
      title={title}
      count={items.length}
      addLabel={t("contacts.add.profiles")}
      onAdd={() => onChange([...items, { label: "", service: "signal", value: "" }])}
    >
      {items.map((p, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: rows have no id; order is their identity
        <div key={i} className="flex gap-2">
          <Select
            value={
              (PROFILE_SERVICES as readonly string[]).includes(p.service) ? p.service : "other"
            }
            onValueChange={(service) => onChange(update(items, i, { service }))}
          >
            <SelectTrigger
              className="w-32 shrink-0 sm:w-36"
              aria-label={`${title} ${i + 1}: ${t("contacts.fields.service")}`}
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {PROFILE_SERVICES.map((s) => (
                <SelectItem key={s} value={s}>
                  {t(`contacts.services.${s}`)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Input
            value={p.value}
            autoFocus={!p.value && i === items.length - 1}
            onChange={(e) => onChange(update(items, i, { value: e.target.value }))}
            placeholder={t("contacts.fields.handle")}
            aria-label={`${title} ${i + 1}`}
            className="h-11 min-w-0 flex-1 rounded-xl"
          />
          <RemoveButton
            label={t("contacts.remove")}
            onClick={() => onChange(items.filter((_, j) => j !== i))}
          />
        </div>
      ))}
    </Rows>
  );
}

function DateRows({
  items,
  onChange,
}: {
  items: ContactDate[];
  onChange: (v: ContactDate[]) => void;
}) {
  const { t } = useTranslation();
  const title = t("contacts.fields.dates");
  return (
    <Rows
      title={title}
      count={items.length}
      addLabel={t("contacts.add.dates")}
      onAdd={() => onChange([...items, { label: "anniversary", date: "" }])}
    >
      {items.map((d, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: rows have no id; order is their identity
        <div key={i} className="flex gap-2">
          <LabelPicker
            kind="dates"
            value={d.label ?? ""}
            onChange={(label) => onChange(update(items, i, { label }))}
            ariaLabel={`${title} ${i + 1}: ${t("contacts.labels.label")}`}
          />
          <Input
            type="date"
            value={d.date}
            onChange={(e) => onChange(update(items, i, { date: e.target.value }))}
            aria-label={`${title} ${i + 1}`}
            className="h-11 min-w-0 flex-1 rounded-xl"
          />
          <RemoveButton
            label={t("contacts.remove")}
            onClick={() => onChange(items.filter((_, j) => j !== i))}
          />
        </div>
      ))}
    </Rows>
  );
}

function RelatedRows({ items, onChange }: { items: Related[]; onChange: (v: Related[]) => void }) {
  const { t } = useTranslation();
  const title = t("contacts.fields.related");
  return (
    <Rows
      title={title}
      count={items.length}
      addLabel={t("contacts.add.related")}
      onAdd={() => onChange([...items, { label: "spouse", name: "", contact_id: null }])}
    >
      {items.map((r, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: rows have no id; order is their identity
        <div key={i} className="flex gap-2">
          <LabelPicker
            kind="related"
            value={r.label ?? ""}
            onChange={(label) => onChange(update(items, i, { label }))}
            ariaLabel={`${title} ${i + 1}: ${t("contacts.labels.label")}`}
          />
          <Input
            value={r.name}
            autoFocus={!r.name && i === items.length - 1}
            // Typing a new name drops the link to a contact.
            onChange={(e) => onChange(update(items, i, { name: e.target.value, contact_id: null }))}
            aria-label={`${title} ${i + 1}`}
            className="h-11 min-w-0 flex-1 rounded-xl"
          />
          <RemoveButton
            label={t("contacts.remove")}
            onClick={() => onChange(items.filter((_, j) => j !== i))}
          />
        </div>
      ))}
    </Rows>
  );
}

function TagsField({ value, onChange }: { value: string[]; onChange: (v: string[]) => void }) {
  const { t } = useTranslation();
  const id = useId();
  const [draft, setDraft] = useState(value.join(", "));
  return (
    <div className="grid content-start gap-2">
      <Label htmlFor={id}>{t("contacts.groups")}</Label>
      <Input
        id={id}
        value={draft}
        onChange={(e) => {
          setDraft(e.target.value);
          onChange(
            e.target.value
              .split(",")
              .map((x) => x.trim())
              .filter(Boolean),
          );
        }}
        className="h-11 rounded-xl"
      />
      <p className="text-xs text-muted-foreground">{t("contacts.tagsHint")}</p>
    </div>
  );
}
