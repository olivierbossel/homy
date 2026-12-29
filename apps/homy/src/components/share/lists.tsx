import { isManager, useCurrentHousehold, useShareWays, useSpaceOf } from "@homy/core";
import { Check, Link2, Loader2, Trash2, X } from "lucide-react";
import { type ReactNode, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ColorSquare } from "@/components/color-picker";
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
import { type AnyLink, type LinkKind, openShare, type Shareable } from "./store";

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

/** What the links lead to: its words, its address and what can be done with a link. */
export interface ListKind {
  id: LinkKind;
  words: "contacts.links" | "calendar.links";
  testId: string;
  urlOf: (link: ListLink, origin: string) => string;
  revoke: (id: string) => Promise<unknown>;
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
export function ListsPanel<
  T extends { id: string; name: string; color: string; space_id: string; read_only: boolean },
>({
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
  const spaceOf = useSpaceOf();
  const [picked, setPicked] = useState(initial);
  const [fields, setFields] = useState(() => linkFields());
  const [download, setDownload] = useState(true);
  const [notes, setNotes] = useState(false);
  const [edit, setEdit] = useState(false);
  const [busy, setBusy] = useState(false);
  const [made, setMade] = useState<string | null>(null);

  const editable = items.some(
    (i) => picked.includes(i.id) && !i.read_only && spaceOf(i.space_id).space?.role === "edit",
  );
  const create = async () => {
    setBusy(true);
    try {
      const link = await make(picked, {
        ...linkSettings(fields),
        allow_download: download,
        include_notes: notes,
        allow_edit: edit && editable,
      });
      setMade(link.id);
      setFields((f) => ({ ...f, name: "", password: "" }));
      if (link.status === "active") await copy(kind.urlOf(link, origin));
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setBusy(false);
    }
  };
  const live = links.filter((l) => l.status !== "revoked");

  return (
    <>
      <form
        className="grid grid-cols-[minmax(0,1fr)] gap-5"
        aria-label={t("shares.create")}
        onSubmit={(e) => {
          e.preventDefault();
          if (picked.length > 0) void create();
        }}
      >
        <p className="text-sm text-muted-foreground">{t(`${kind.words}.hint`)}</p>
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
          placeholder={items
            .filter((i) => picked.includes(i.id))
            .map((i) => i.name)
            .join(", ")}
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
        <Button type="submit" disabled={busy || picked.length === 0}>
          {busy ? <Loader2 className="animate-spin" /> : <Link2 />}
          {t("shares.create")}
        </Button>
      </form>
      {live.length > 0 && (
        <section aria-labelledby={`${ids}-links`} className="grid gap-2">
          <h3 id={`${ids}-links`} className="text-sm font-medium">
            {t(`${kind.words}.existing`)}
          </h3>
          <ListRows kind={kind} links={live} made={made} onEmail={onEmail} />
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

/** Links to lists, each with its state and what can be done with it. */
export function ListRows({
  kind,
  links,
  made,
  onEmail,
}: {
  kind: ListKind;
  links: ListLink[];
  /** The one just made. */
  made?: string | null;
  onEmail?: (id: string) => void;
}) {
  const { t } = useTranslation();
  const origin = useLinkOrigin();
  const run = useRun();
  return (
    <ul className="grid gap-2" data-testid={kind.testId}>
      {links.map((l) => (
        <LinkRow
          key={l.id}
          link={l}
          address={kind.urlOf(l, origin)}
          made={made === l.id}
          about={[l.name !== l.lists && l.lists, l.include_notes && t(`${kind.words}.withNotes`)]}
          onEmail={onEmail && (() => onEmail(l.id))}
          end={
            l.status !== "revoked" && (
              <Button
                size="sm"
                variant="ghost"
                onClick={() => run(kind.revoke(l.id), t("shares.revoked"))}
              >
                <Trash2 />
                {t("shares.revoke")}
              </Button>
            )
          }
        >
          <Decide link={l} decide={kind.decide} />
        </LinkRow>
      ))}
    </ul>
  );
}

export function useRun() {
  const { t } = useTranslation();
  return (p: Promise<unknown>, done: string) =>
    void p.then(() => toast.success(done)).catch((e) => toast.error(errorMessage(e, t)));
}

/** A guardian's answer to a child's link. */
export function Decide({
  link,
  decide,
}: {
  link: AnyLink;
  decide: (id: string, approve: boolean) => Promise<unknown>;
}) {
  const { t } = useTranslation();
  const manager = isManager(useCurrentHousehold()?.role);
  const run = useRun();
  if (link.status !== "pending" || !manager || link.mine) return null;
  return (
    <>
      <Button size="sm" onClick={() => run(decide(link.id, true), t("shares.approved"))}>
        <Check />
        {t("shares.approve")}
      </Button>
      <Button
        size="sm"
        variant="outline"
        onClick={() => run(decide(link.id, false), t("shares.refused"))}
      >
        <X />
        {t("shares.refuse")}
      </Button>
    </>
  );
}

/** In Settings → Shared links: the links of one kind, when there are any. */
export function LinksSection({
  kind,
  title,
  links,
}: {
  kind: ListKind;
  title: string;
  links: ListLink[];
}) {
  const canMail = useShareWays(links.length > 0).data?.email === true;
  if (links.length === 0) return null;
  const send = (id: string) => {
    const link = links.find((l) => l.id === id);
    if (link) openShare({ name: link.name, send: { kind: kind.id, link } });
  };
  return (
    <div className="mt-6 grid gap-3">
      <h3 className="text-sm font-medium">{title}</h3>
      <ListRows kind={kind} links={links} onEmail={canMail ? send : undefined} />
    </div>
  );
}
