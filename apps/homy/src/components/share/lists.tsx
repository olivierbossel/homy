import { useSpaceOf } from "@homy/core";
import { Check, Link2, Loader2 } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ColorSquare } from "@/components/color-picker";
import type { ItemAction } from "@/components/item-menu";
import { BySpace, useBySpace, useSpaceName } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Label, Legend } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { errorMessage } from "@/lib/errors";
import {
  LinkFields,
  LinkOption,
  LinkRow,
  linkFields,
  linkSettings,
  useCopyAddress,
  useLinkOrigin,
} from "./fields";
import { PeoplePanel } from "./people";
import type { SharedLink } from "./sources";
import type { AnyLink, LinkKind, Shareable } from "./store";

/** A link to lists of the member (address books, calendars). */
export interface ListLink extends AnyLink {
  /** The names of its lists, which it goes by without a name of its own. */
  lists: string;
  include_notes: boolean;
}

/** What a new link lets its visitors do. */
export interface ListLinkOptions {
  name: string | null;
  expires_at?: string | null;
  password?: string | null;
  allow_download: boolean;
  include_notes: boolean;
  allow_edit: boolean;
}

/** An address book or a calendar. */
interface ListItem {
  id: string;
  name: string;
  color: string;
  space_id: string;
  read_only: boolean;
}

/** What the links lead to: its words, its address and what can be done with a link. */
export interface ListKind {
  id: LinkKind;
  words: "contacts.links" | "calendar.links";
  testId: string;
  urlOf: (link: ListLink, origin: string) => string;
  /** The lists of a link that the member sees. */
  idsOf: (link: ListLink) => string[];
  /** Without `ids`, it keeps its lists. */
  update: (id: string, ids: string[] | undefined, options: ListLinkOptions) => Promise<ListLink>;
  revoke: (id: string) => Promise<unknown>;
  forget: (id: string) => Promise<unknown>;
  decide: (id: string, approve: boolean) => Promise<unknown>;
}

/** In Homy, from the menu of a page: pick one of the member's lists, then who sees it. */
export function ListPeople<
  T extends { id: string; name: string; color: string; space_id: string },
>({
  label,
  first,
  items,
  shareable,
  onClose,
}: {
  label: string;
  /** The one picked first. */
  first?: string;
  items: T[];
  shareable: (item: T) => Shareable;
  onClose: () => void;
}) {
  const id = useId();
  const groups = useBySpace()(items);
  const spaceName = useSpaceName();
  const [picked, setPicked] = useState(first);
  // The member's own come first.
  const item = items.find((i) => i.id === picked) ?? groups[0]?.list[0];
  const people = item && shareable(item).people;
  if (!people) return null;
  return (
    <>
      <div className="grid gap-2">
        <Label htmlFor={id}>{label}</Label>
        <Select value={item.id} onValueChange={setPicked}>
          <SelectTrigger id={id} className="w-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {groups.map((g) => (
              <SelectGroup key={g.space.id}>
                <SelectLabel>{spaceName(g.space)}</SelectLabel>
                {g.list.map((i) => (
                  <SelectItem key={i.id} value={i.id}>
                    <ColorSquare color={i.color} />
                    {i.name}
                  </SelectItem>
                ))}
              </SelectGroup>
            ))}
          </SelectContent>
        </Select>
      </div>
      <PeoplePanel key={item.id} name={item.name} item={people} onClose={onClose} />
    </>
  );
}

/**
 * Share lists by one link: pick them, how long the link works, a password, and what visitors get.
 * They only look unless the member says otherwise, each time. The member's links are below, to copy
 * again or stop.
 */
export function ListsPanel<T extends ListItem>({
  kind,
  initial,
  items,
  extra,
  links,
  create: make,
  onEmail,
}: {
  kind: ListKind;
  /** Those picked first. */
  initial: string[];
  items: T[];
  /** After a list's name (how much it holds). */
  extra?: (item: T) => ReactNode;
  links: ListLink[];
  create: (ids: string[], options: ListLinkOptions) => Promise<ListLink>;
  onEmail?: (id: string) => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const copy = useCopyAddress();
  const origin = useLinkOrigin();
  const [made, setMade] = useState<string | null>(null);
  const [editing, setEditing] = useState<ListLink | null>(null);
  const live = links.filter((l) => l.status !== "revoked");

  return (
    <>
      {editing ? (
        <EditListLink
          key={editing.id}
          kind={kind}
          items={items}
          extra={extra}
          link={editing}
          onDone={() => setEditing(null)}
        />
      ) : (
        <ListLinkForm
          kind={kind}
          items={items}
          extra={extra}
          initial={initial}
          onSave={async (picked, options) => {
            const link = await make(picked, options);
            setMade(link.id);
            if (link.status === "active") await copy(kind.urlOf(link, origin));
          }}
        />
      )}
      {live.length > 0 && (
        <section aria-labelledby={`${ids}-links`} className="grid gap-2">
          <h3 id={`${ids}-links`} className="text-sm font-medium">
            {t(`${kind.words}.existing`)}
          </h3>
          <ListRows
            kind={kind}
            links={live}
            made={made}
            onEmail={onEmail}
            editing={editing?.id}
            onEdit={(l) => setEditing(editing?.id === l.id ? null : l)}
            onStopped={(id) => setEditing((e) => (e?.id === id ? null : e))}
          />
          {live.some((l) => l.status === "pending") && (
            <p className="text-xs text-muted-foreground">{t("shares.pendingHint")}</p>
          )}
          {live.some((l) => !l.url) && (
            <p className="text-xs text-muted-foreground">{t("shares.localHint")}</p>
          )}
        </section>
      )}
    </>
  );
}

interface ListForm<T> {
  kind: ListKind;
  items: T[];
  /** After a list's name (how much it holds). */
  extra?: (item: T) => ReactNode;
}

/** Change one link to lists, whose address stays the same. */
export function EditListLink<T extends ListItem>({
  link,
  onDone,
  ...form
}: ListForm<T> & { link: ListLink; onDone: () => void }) {
  const { t } = useTranslation();
  const before = form.kind.idsOf(link);
  return (
    <ListLinkForm
      {...form}
      link={link}
      initial={before}
      onCancel={onDone}
      onSave={async (picked, options) => {
        const same = picked.length === before.length && picked.every((i) => before.includes(i));
        const now = await form.kind.update(link.id, same ? undefined : picked, options);
        toast.success(t(now.status === "pending" ? "shares.pendingHint" : "shares.changed"));
        onDone();
      }}
    />
  );
}

/** Which lists a link shows and what its visitors get: a new link, or `link` to change. */
function ListLinkForm<T extends ListItem>({
  kind,
  items,
  extra,
  link,
  initial,
  onSave,
  onCancel,
}: ListForm<T> & {
  link?: ListLink;
  /** Those picked first. */
  initial: string[];
  onSave: (picked: string[], options: ListLinkOptions) => Promise<void>;
  onCancel?: () => void;
}) {
  const { t } = useTranslation();
  const spaceOf = useSpaceOf();
  const [picked, setPicked] = useState(initial);
  const [fields, setFields] = useState(() =>
    linkFields(link, link && link.name !== link.lists ? link.name : ""),
  );
  const [download, setDownload] = useState(link?.allow_download ?? true);
  const [notes, setNotes] = useState(link?.include_notes ?? false);
  const [edit, setEdit] = useState(link?.allow_edit ?? false);
  const [busy, setBusy] = useState(false);

  // What a link already allows stays allowed: it works with its creator's rights.
  const editable =
    !!link?.allow_edit ||
    items.some(
      (i) => picked.includes(i.id) && !i.read_only && spaceOf(i.space_id).space?.role === "edit",
    );
  // A manager may change a link to lists they don't see.
  const ready = picked.length > 0 || (!!link && initial.length === 0);
  const save = async () => {
    setBusy(true);
    try {
      await onSave(picked, {
        ...linkSettings(fields),
        allow_download: download,
        include_notes: notes,
        allow_edit: edit && editable,
      });
      if (!link) setFields((f) => ({ ...f, name: "", password: "" }));
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setBusy(false);
    }
  };
  const Icon = link ? Check : Link2;

  return (
    <form
      className="grid grid-cols-[minmax(0,1fr)] gap-5"
      aria-label={link ? t("shares.changeTitle") : t("shares.create")}
      onSubmit={(e) => {
        e.preventDefault();
        if (ready) void save();
      }}
    >
      {!link && <p className="text-sm text-muted-foreground">{t(`${kind.words}.hint`)}</p>}
      <fieldset className="grid gap-3">
        <Legend>{t(`${kind.words}.lists`)}</Legend>
        <BySpace items={items}>
          {(i) => (
            <li key={i.id} className="rounded-row transition hover:bg-accent">
              <Label
                variant="choice"
                className="flex min-h-(--control-sm) min-w-0 cursor-pointer items-center gap-3 px-3 py-2"
              >
                <Checkbox
                  checked={picked.includes(i.id)}
                  onCheckedChange={(c) =>
                    setPicked((p) =>
                      c === true ? [...p, i.id] : p.filter((other) => other !== i.id),
                    )
                  }
                  aria-label={i.name}
                />
                <ColorSquare color={i.color} />
                <span className="truncate">{i.name}</span>
                {extra?.(i)}
              </Label>
            </li>
          )}
        </BySpace>
      </fieldset>
      <LinkFields
        value={fields}
        onChange={setFields}
        link={link}
        placeholder={
          items
            .filter((i) => picked.includes(i.id))
            .map((i) => i.name)
            .join(", ") ||
          (link?.lists ?? "")
        }
      />
      <LinkOption label={t(`${kind.words}.download`)} checked={download} onChange={setDownload} />
      <LinkOption label={t(`${kind.words}.notes`)} checked={notes} onChange={setNotes} />
      <LinkOption
        label={t(`${kind.words}.edit`)}
        hint={t(`${kind.words}.editHint`)}
        checked={edit && editable}
        disabled={!editable}
        onChange={setEdit}
      />
      <div className="flex gap-2">
        {onCancel && (
          <Button type="button" variant="outline" className="flex-1" onClick={onCancel}>
            {t("shares.cancel")}
          </Button>
        )}
        <Button type="submit" className="flex-1" disabled={busy || !ready}>
          {busy ? <Loader2 className="animate-spin" /> : <Icon />}
          {link ? t("shares.save") : t("shares.create")}
        </Button>
      </div>
    </form>
  );
}

/** What to say of a link to lists: which ones, and whether their notes come with them. */
const useAbout = (kind: ListKind) => {
  const { t } = useTranslation();
  return (l: ListLink) => [
    l.name !== l.lists && l.lists,
    l.include_notes && t(`${kind.words}.withNotes`),
  ];
};

/** Links to lists, each with its state and what can be done with it. */
function ListRows({
  kind,
  links,
  made,
  onEmail,
  editing,
  onEdit,
  onStopped,
}: {
  kind: ListKind;
  links: ListLink[];
  /** The one just made. */
  made: string | null;
  onEmail?: (id: string) => void;
  /** The one being changed. */
  editing?: string;
  onEdit: (link: ListLink) => void;
  onStopped: (id: string) => void;
}) {
  const { t } = useTranslation();
  const origin = useLinkOrigin();
  const run = useRun();
  const about = useAbout(kind);
  return (
    <ul className="grid gap-2" data-testid={kind.testId}>
      {links.map((l) => (
        <LinkRow
          key={l.id}
          link={l}
          address={kind.urlOf(l, origin)}
          made={made === l.id}
          about={about(l)}
          onEmail={onEmail && (() => onEmail(l.id))}
          editing={editing === l.id}
          onEdit={() => onEdit(l)}
          onStop={() =>
            run(
              kind.revoke(l.id).then(() => onStopped(l.id)),
              t("shares.revoked"),
            )
          }
        />
      ))}
    </ul>
  );
}

/** The member's links to lists, for the page of everything they share. */
export function useListLinks(
  kind: ListKind,
  type: SharedLink["type"],
  query: { data?: ListLink[]; isLoading: boolean },
  edit: (link: ListLink, done: () => void) => ReactNode,
  place: ItemAction,
): SharedLink[] | undefined {
  const origin = useLinkOrigin();
  const about = useAbout(kind);
  if (query.isLoading) return undefined;
  return (query.data ?? []).map((link) => ({
    kind: kind.id,
    type,
    link,
    address: kind.urlOf(link, origin),
    about: about(link),
    place: link.status !== "gone" && kind.idsOf(link).length > 0 && place,
    edit: (done) => edit(link, done),
    stop: () => kind.revoke(link.id),
    forget: () => kind.forget(link.id),
    decide: kind.decide,
  }));
}

export function useRun() {
  const { t } = useTranslation();
  return (p: Promise<unknown>, done: string) =>
    void p.then(() => toast.success(done)).catch((e) => toast.error(errorMessage(e, t)));
}
