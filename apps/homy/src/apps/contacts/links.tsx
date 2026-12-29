import {
  type ContactShareLink,
  contactShareUrl,
  isManager,
  useAddressBooks,
  useContactShareOps,
  useContactShares,
  useCurrentHousehold,
} from "@homy/core";
import { Check, Copy, Link2, Loader2, Lock, Trash2, X } from "lucide-react";
import { useEffect, useId, useState } from "react";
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
import { Label, Legend } from "@/components/ui/label";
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

function useCopyLink() {
  const { t } = useTranslation();
  const origin = useLinkOrigin();
  return async (link: ContactShareLink) => {
    try {
      await navigator.clipboard.writeText(contactShareUrl(link, origin));
      toast.success(t("shares.copied"));
    } catch {
      toast.error(t("shares.copyFailed"));
    }
  };
}

/**
 * Share address books by one link: pick the books, how long the link works, a password, and what
 * visitors get. The member's links are below, to copy again or stop.
 */
export function ShareBooksDialog({
  initial,
  onClose,
}: {
  /** The books picked first; closed when null. */
  initial: string[] | null;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const open = !!initial;
  const books = useAddressBooks().data ?? [];
  const links = useContactShares(false, open);
  const ops = useContactShareOps();
  const copy = useCopyLink();
  const [picked, setPicked] = useState<string[]>([]);
  const [expiry, setExpiry] = useState<(typeof EXPIRY)[number]>("never");
  const [password, setPassword] = useState("");
  const [download, setDownload] = useState(true);
  const [notes, setNotes] = useState(false);
  // Visitors only look, unless the member says otherwise each time.
  const [edit, setEdit] = useState(false);
  const [busy, setBusy] = useState(false);
  const [made, setMade] = useState<string | null>(null);

  useEffect(() => {
    if (!initial) return;
    setPicked(initial);
    setExpiry("never");
    setPassword("");
    setDownload(true);
    setNotes(false);
    setEdit(false);
    setMade(null);
  }, [initial]);

  const create = async () => {
    if (picked.length === 0) {
      toast.error(t("contacts.links.pick"));
      return;
    }
    setBusy(true);
    try {
      const link = await ops.create({
        address_book_ids: picked,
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
      setPassword("");
      if (link.status === "active") await copy(link);
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setBusy(false);
    }
  };
  const editable = books.some((b) => picked.includes(b.id) && !b.read_only);
  const live = (links.data ?? []).filter((l) => l.status !== "revoked");

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="lg">
        <DialogHeader>
          <DialogTitle>{t("contacts.links.title")}</DialogTitle>
          <DialogDescription>{t("contacts.links.hint")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          <fieldset className="grid gap-3">
            <Legend>{t("contacts.links.books")}</Legend>
            <BySpace items={books}>
              {(b) => (
                <li key={b.id} className="rounded-row transition hover:bg-accent">
                  <Label
                    variant="choice"
                    className="flex min-h-(--control-sm) min-w-0 cursor-pointer items-center gap-3 px-3 py-2"
                  >
                    <Checkbox
                      checked={picked.includes(b.id)}
                      onCheckedChange={(c) =>
                        setPicked((p) =>
                          c === true ? [...p, b.id] : p.filter((other) => other !== b.id),
                        )
                      }
                      aria-label={b.name}
                    />
                    <ColorSquare color={b.color} />
                    <span className="truncate">{b.name}</span>
                    <span className="text-xs text-muted-foreground tabular-nums">{b.count}</span>
                  </Label>
                </li>
              )}
            </BySpace>
          </fieldset>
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
          <div className="flex items-center justify-between gap-3">
            <Label variant="choice" htmlFor={`${ids}-download`}>
              {t("contacts.links.download")}
            </Label>
            <Switch id={`${ids}-download`} checked={download} onCheckedChange={setDownload} />
          </div>
          <div className="flex items-center justify-between gap-3">
            <Label variant="choice" htmlFor={`${ids}-notes`}>
              {t("contacts.links.notes")}
            </Label>
            <Switch id={`${ids}-notes`} checked={notes} onCheckedChange={setNotes} />
          </div>
          <div className="flex items-center justify-between gap-3">
            <div className="grid gap-1">
              <Label variant="choice" htmlFor={`${ids}-edit`}>
                {t("contacts.links.edit")}
              </Label>
              <p id={`${ids}-edit-hint`} className="text-xs text-muted-foreground">
                {t("contacts.links.editHint")}
              </p>
            </div>
            <Switch
              id={`${ids}-edit`}
              aria-describedby={`${ids}-edit-hint`}
              checked={edit && editable}
              disabled={!editable}
              onCheckedChange={setEdit}
            />
          </div>
          {live.length > 0 && (
            <section aria-labelledby={`${ids}-links`} className="grid gap-2">
              <h3 id={`${ids}-links`} className="text-sm font-medium">
                {t("contacts.links.existing")}
              </h3>
              <LinkRows links={live} made={made} />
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

/** Links to address books, each with its state and what can be done with it. */
function LinkRows({ links, made }: { links: ContactShareLink[]; made?: string | null }) {
  const { t, i18n } = useTranslation();
  const manager = isManager(useCurrentHousehold()?.role);
  const ops = useContactShareOps();
  const copy = useCopyLink();
  const date = (iso: string) =>
    new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium" }).format(new Date(iso));
  const run = (p: Promise<unknown>, done: string) =>
    void p.then(() => toast.success(done)).catch((e) => toast.error(errorMessage(e, t)));
  return (
    <ul className="grid gap-2" data-testid="contact-links">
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
                !l.mine && t("shares.by", { name: l.created_by_name }),
                l.expires_at
                  ? t("shares.until", { date: date(l.expires_at) })
                  : t("shares.noExpiry"),
                t("shares.views", { count: l.views }),
                !l.allow_download && t("shares.viewOnly"),
                l.include_notes && t("contacts.links.withNotes"),
                l.allow_edit && t("contacts.links.canEdit"),
              ]
                .filter(Boolean)
                .join(" · ")}
            </span>
          </span>
          {l.status === "pending" && manager && !l.mine && (
            <>
              <Button size="sm" onClick={() => run(ops.decide(l.id, true), t("shares.approved"))}>
                <Check />
                {t("shares.approve")}
              </Button>
              <Button
                size="sm"
                variant="outline"
                onClick={() => run(ops.decide(l.id, false), t("shares.refused"))}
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
              onClick={() => run(ops.revoke(l.id), t("shares.revoked"))}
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

/** In Settings → Shared links: the links to address books, when there are any. */
export function ContactLinksSettings({ everyone }: { everyone: boolean }) {
  const { t } = useTranslation();
  const links = useContactShares(everyone).data ?? [];
  if (links.length === 0) return null;
  return (
    <div className="mt-6 grid gap-3">
      <h3 className="text-sm font-medium">{t("contacts.books.title")}</h3>
      <LinkRows links={links} />
    </div>
  );
}
