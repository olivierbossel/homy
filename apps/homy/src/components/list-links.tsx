import { isManager, useCurrentHousehold, useSpaceOf } from "@homy/core";
import { Check, Copy, Link2, Loader2, Lock, Trash2, X } from "lucide-react";
import { type ReactNode, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ColorSquare } from "@/components/color-picker";
import { useLinkOrigin } from "@/components/share-link";
import { BySpace } from "@/components/spaces";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogBody,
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
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { errorMessage } from "@/lib/errors";

const EXPIRY = ["never", "1", "7", "30"] as const;

/** A link to lists of the member (address books, calendars). */
export interface ListLink {
  id: string;
  name: string;
  /** The names of its lists, which it goes by without a name of its own. */
  lists: string;
  token: string;
  url?: string | null;
  status: string;
  expires_at?: string | null;
  has_password: boolean;
  allow_download: boolean;
  include_notes: boolean;
  allow_edit: boolean;
  views: number;
  mine: boolean;
  created_by_name: string;
}

/** What a new link lets its visitors do. */
export interface LinkOptions {
  name: string | null;
  expires_at: string | null;
  password: string | null;
  allow_download: boolean;
  include_notes: boolean;
  allow_edit: boolean;
}

/** What the links lead to: its words, its address and what can be done with a link. */
export interface LinkKind {
  words: "contacts.links" | "calendar.links";
  testId: string;
  urlOf: (link: ListLink, origin: string) => string;
  revoke: (id: string) => Promise<unknown>;
  decide: (id: string, approve: boolean) => Promise<unknown>;
}

function useCopyLink(kind: LinkKind) {
  const { t } = useTranslation();
  const origin = useLinkOrigin();
  return async (link: ListLink) => {
    try {
      await navigator.clipboard.writeText(kind.urlOf(link, origin));
      toast.success(t("shares.copied"));
    } catch {
      toast.error(t("shares.copyFailed"));
    }
  };
}

/**
 * Share lists by one link: pick them, how long the link works, a password, and what visitors get.
 * They only look unless the member says otherwise, each time. The member's links are below, to copy
 * again or stop.
 */
export function ShareListsDialog<
  T extends { id: string; name: string; color: string; space_id: string; read_only: boolean },
>({
  kind,
  initial,
  onClose,
  items,
  extra,
  links,
  create: make,
}: {
  kind: LinkKind;
  /** Those picked first; closed when null. */
  initial: string[] | null;
  onClose: () => void;
  items: T[];
  /** After a list's name (how much it holds). */
  extra?: (item: T) => ReactNode;
  links: ListLink[];
  create: (ids: string[], options: LinkOptions) => Promise<ListLink>;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const copy = useCopyLink(kind);
  const spaceOf = useSpaceOf();
  const [picked, setPicked] = useState<string[]>([]);
  const [name, setName] = useState("");
  const [expiry, setExpiry] = useState<(typeof EXPIRY)[number]>("never");
  const [password, setPassword] = useState("");
  const [download, setDownload] = useState(true);
  const [notes, setNotes] = useState(false);
  const [edit, setEdit] = useState(false);
  const [busy, setBusy] = useState(false);
  const [made, setMade] = useState<string | null>(null);

  useEffect(() => {
    if (!initial) return;
    setPicked(initial);
    setName("");
    setExpiry("never");
    setPassword("");
    setDownload(true);
    setNotes(false);
    setEdit(false);
    setMade(null);
  }, [initial]);

  const editable = items.some(
    (i) => picked.includes(i.id) && !i.read_only && spaceOf(i.space_id).space?.role === "edit",
  );
  const create = async () => {
    setBusy(true);
    try {
      const link = await make(picked, {
        name: name.trim() || null,
        expires_at:
          expiry === "never"
            ? null
            : new Date(Date.now() + Number(expiry) * 86_400_000).toISOString(),
        password: password.trim() || null,
        allow_download: download,
        include_notes: notes,
        allow_edit: edit && editable,
      });
      setMade(link.id);
      setName("");
      setPassword("");
      if (link.status === "active") await copy(link);
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setBusy(false);
    }
  };
  const live = links.filter((l) => l.status !== "revoked");

  return (
    <Dialog open={!!initial} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="lg">
        <DialogHeader>
          <DialogTitle>{t(`${kind.words}.title`)}</DialogTitle>
          <DialogDescription>{t(`${kind.words}.hint`)}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          <fieldset className="grid gap-3">
            <legend className="mb-2 text-sm font-medium">{t(`${kind.words}.lists`)}</legend>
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
          <div className="grid gap-1.5">
            <Label htmlFor={`${ids}-name`}>{t("shares.name")}</Label>
            <Input
              id={`${ids}-name`}
              value={name}
              maxLength={100}
              autoComplete="off"
              placeholder={items
                .filter((i) => picked.includes(i.id))
                .map((i) => i.name)
                .join(", ")}
              aria-describedby={`${ids}-name-hint`}
              onChange={(e) => setName(e.target.value)}
            />
            <p id={`${ids}-name-hint`} className="text-xs text-muted-foreground">
              {t("shares.nameHint")}
            </p>
          </div>
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="grid gap-1.5">
              <Label htmlFor={`${ids}-expiry`}>{t("shares.expires")}</Label>
              <Select value={expiry} onValueChange={(v) => setExpiry(v as typeof expiry)}>
                <SelectTrigger id={`${ids}-expiry`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {EXPIRY.map((e) => (
                    <SelectItem key={e} value={e}>
                      {e === "never" ? t("shares.never") : t("shares.inDays", { count: Number(e) })}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="grid gap-1.5">
              <Label htmlFor={`${ids}-password`}>{t("shares.password")}</Label>
              <Input
                id={`${ids}-password`}
                type="password"
                autoComplete="new-password"
                value={password}
                placeholder={t("shares.passwordNone")}
                onChange={(e) => setPassword(e.target.value)}
              />
            </div>
          </div>
          <Option label={t(`${kind.words}.download`)} checked={download} onChange={setDownload} />
          <Option label={t(`${kind.words}.notes`)} checked={notes} onChange={setNotes} />
          <Option
            label={t(`${kind.words}.edit`)}
            hint={t(`${kind.words}.editHint`)}
            checked={edit && editable}
            disabled={!editable}
            onChange={setEdit}
          />
          {live.length > 0 && (
            <section aria-labelledby={`${ids}-links`} className="grid gap-2">
              <h3 id={`${ids}-links`} className="text-sm font-medium">
                {t(`${kind.words}.existing`)}
              </h3>
              <LinkRows kind={kind} links={live} made={made} />
              {live.some((l) => l.status === "pending") && (
                <p className="text-xs text-muted-foreground">{t("shares.pendingHint")}</p>
              )}
              {live.some((l) => !l.url) && (
                <p className="text-xs text-muted-foreground">{t("shares.localHint")}</p>
              )}
            </section>
          )}
        </DialogBody>
        <DialogFooter>
          <Button onClick={() => void create()} disabled={busy || picked.length === 0}>
            {busy ? <Loader2 className="animate-spin" /> : <Link2 />}
            {t("shares.create")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function Option({
  label,
  hint,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  const id = useId();
  return (
    <div className="flex items-center justify-between gap-3">
      <div className="grid gap-1">
        <Label variant="choice" htmlFor={id}>
          {label}
        </Label>
        {hint && (
          <p id={`${id}-hint`} className="text-xs text-muted-foreground">
            {hint}
          </p>
        )}
      </div>
      <Switch
        id={id}
        aria-describedby={hint ? `${id}-hint` : undefined}
        checked={checked}
        disabled={disabled}
        onCheckedChange={onChange}
      />
    </div>
  );
}

/** Links, each with its state and what can be done with it. */
export function LinkRows({
  kind,
  links,
  made,
}: {
  kind: LinkKind;
  links: ListLink[];
  /** The one just made. */
  made?: string | null;
}) {
  const { t, i18n } = useTranslation();
  const manager = isManager(useCurrentHousehold()?.role);
  const copy = useCopyLink(kind);
  const date = (iso: string) =>
    new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium" }).format(new Date(iso));
  const run = (p: Promise<unknown>, done: string) =>
    void p.then(() => toast.success(done)).catch((e) => toast.error(errorMessage(e, t)));
  return (
    <ul className="grid gap-2" data-testid={kind.testId}>
      {links.map((l) => (
        <li
          key={l.id}
          className="flex flex-wrap items-center gap-2 rounded-xl bg-secondary/60 px-4 py-3 text-sm"
        >
          <span className="grid min-w-0 flex-1 basis-48 gap-0.5">
            <span className="flex min-w-0 items-center gap-2">
              <span className="truncate font-medium">{l.name}</span>
              <Badge variant={l.status === "active" ? "secondary" : "outline"}>
                {t(`shares.status_${l.status}`)}
              </Badge>
              {l.has_password && (
                <Lock
                  className="size-3.5 shrink-0 text-muted-foreground"
                  aria-label={t("shares.withPassword")}
                />
              )}
              {made === l.id && (
                <Check className="size-3.5 shrink-0 text-primary" aria-label={t("shares.new")} />
              )}
            </span>
            <span className="text-xs text-muted-foreground">
              {[
                l.name !== l.lists && l.lists,
                !l.mine && t("shares.by", { name: l.created_by_name }),
                l.expires_at
                  ? t("shares.until", { date: date(l.expires_at) })
                  : t("shares.noExpiry"),
                t("shares.views", { count: l.views }),
                !l.allow_download && t("shares.viewOnly"),
                l.include_notes && t(`${kind.words}.withNotes`),
                l.allow_edit && t(`${kind.words}.canEdit`),
              ]
                .filter(Boolean)
                .join(" · ")}
            </span>
          </span>
          {l.status === "pending" && manager && !l.mine && (
            <>
              <Button size="sm" onClick={() => run(kind.decide(l.id, true), t("shares.approved"))}>
                <Check />
                {t("shares.approve")}
              </Button>
              <Button
                size="sm"
                variant="outline"
                onClick={() => run(kind.decide(l.id, false), t("shares.refused"))}
              >
                <X />
                {t("shares.refuse")}
              </Button>
            </>
          )}
          {l.status === "active" && (
            <Button size="sm" variant="outline" onClick={() => void copy(l)}>
              <Copy />
              {t("shares.copy")}
            </Button>
          )}
          {l.status !== "revoked" && (
            <Button
              size="sm"
              variant="ghost"
              onClick={() => run(kind.revoke(l.id), t("shares.revoked"))}
            >
              <Trash2 />
              {t("shares.revoke")}
            </Button>
          )}
        </li>
      ))}
    </ul>
  );
}

/** In Settings → Shared links: the links of one kind, when there are any. */
export function LinksSection({
  kind,
  title,
  links,
}: {
  kind: LinkKind;
  title: string;
  links: ListLink[];
}) {
  if (links.length === 0) return null;
  return (
    <div className="mt-6 grid gap-3">
      <h3 className="text-sm font-medium">{title}</h3>
      <LinkRows kind={kind} links={links} />
    </div>
  );
}
