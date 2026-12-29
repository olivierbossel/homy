import {
  type FilesShareLink,
  shareUrl,
  useAlbumReach,
  useFilesShareOps,
  useFilesShares,
  useShareBase,
} from "@homy/core";
import { Check, Copy, Link2, Lock, Pencil, Trash2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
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

/** Where share links open: the page's own address in a browser, else the server's. */
export function useLinkOrigin(): string {
  const base = useShareBase();
  return window.location.protocol.startsWith("http") ? window.location.origin : base;
}

/** Copy a link to the clipboard, with a toast. */
export function useCopyLink() {
  const { t } = useTranslation();
  const origin = useLinkOrigin();
  return async (link: FilesShareLink) => {
    try {
      await navigator.clipboard.writeText(shareUrl(link, origin));
      toast.success(t("shares.copied"));
    } catch {
      toast.error(t("shares.copyFailed"));
    }
  };
}

/** A link's state, as a badge. */
export function ShareStatus({ link }: { link: FilesShareLink }) {
  const { t } = useTranslation();
  return (
    <Badge variant={link.status === "active" ? "secondary" : "outline"}>
      {t(`shares.status_${link.status}`)}
    </Badge>
  );
}

/** What a link opens: a file or a folder of Files, or an album of Photos. */
export type LinkedItem =
  | { path: string; name: string }
  | {
      albumId: string;
      name: string;
      /** The member can edit the album: they may let visitors add photos to it. */
      editable: boolean;
    };

/**
 * Share a file, a folder or an album by link: make a link (expiry, password, downloads; for an
 * album also visitors' photos and locations), copy it, and change or stop the links it already has.
 */
export function ShareDialog({ item, onClose }: { item: LinkedItem | null; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <Dialog open={!!item} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="lg">
        <DialogHeader>
          <DialogTitle className="truncate pr-8 leading-tight">
            {t("shares.title", { name: item?.name })}
          </DialogTitle>
          <DialogDescription>
            {t(item && "albumId" in item ? "shares.albumHint" : "shares.hint")}
          </DialogDescription>
        </DialogHeader>
        <DialogBody>{item && <Links item={item} />}</DialogBody>
      </DialogContent>
    </Dialog>
  );
}

function Links({ item }: { item: LinkedItem }) {
  const { t, i18n } = useTranslation();
  const album = "albumId" in item ? item : null;
  const links = useFilesShares("albumId" in item ? { album: item.albumId } : { path: item.path });
  const ops = useFilesShareOps();
  const copy = useCopyLink();
  const [made, setMade] = useState<string | null>(null);
  const [editing, setEditing] = useState<FilesShareLink | null>(null);
  const date = (iso: string) =>
    new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium" }).format(new Date(iso));
  const list = links.data ?? [];
  const live = list.filter((l) => l.status !== "revoked");
  const local = live.some((l) => !l.url);

  const stop = async (l: FilesShareLink) => {
    try {
      await ops.revoke(l.id);
      if (editing?.id === l.id) setEditing(null);
      toast.success(t("shares.revoked"));
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };

  return (
    <>
      <LinkForm
        // Another link is another form.
        key={editing?.id ?? "new"}
        item={item}
        link={editing}
        date={date}
        onCancel={() => setEditing(null)}
        onSave={async (settings) => {
          if (editing) {
            const link = await ops.update(editing.id, settings);
            setEditing(null);
            toast.success(t(link.status === "pending" ? "shares.pendingHint" : "shares.changed"));
            return;
          }
          const link = await ops.create({
            ...("albumId" in item ? { album_id: item.albumId } : { path: item.path }),
            ...settings,
          });
          setMade(link.id);
          if (link.status === "active") await copy(link);
        }}
      />

      {live.length > 0 && (
        <section aria-label={t("shares.existing")} className="grid gap-2">
          <h3 className="text-sm font-medium">{t("shares.existing")}</h3>
          <ul className="grid gap-1.5" data-testid="share-links">
            {live.map((l) => (
              <li
                key={l.id}
                className="flex flex-wrap items-center gap-2 rounded-lg bg-secondary/60 px-3 py-2 text-sm"
              >
                <span className="grid min-w-0 flex-1 basis-48">
                  {l.label && <span className="truncate font-medium">{l.label}</span>}
                  <span className="flex items-center gap-1.5">
                    <ShareStatus link={l} />
                    {l.has_password && (
                      <Lock
                        className="size-3.5 text-muted-foreground"
                        aria-label={t("shares.withPassword")}
                      />
                    )}
                    {made === l.id && (
                      <Check className="size-3.5 text-primary" aria-label={t("shares.new")} />
                    )}
                  </span>
                  <span className="text-xs text-muted-foreground">
                    {[
                      l.expires_at
                        ? t("shares.until", { date: date(l.expires_at) })
                        : t("shares.noExpiry"),
                      t("shares.views", { count: l.views }),
                      !l.allow_download && t("shares.viewOnly"),
                      l.allow_uploads && t("shares.takesPhotos"),
                      l.strip_location && t("shares.withoutLocation"),
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                </span>
                <span className="flex flex-wrap gap-1">
                  {l.status === "active" && (
                    <Button size="sm" variant="outline" onClick={() => void copy(l)}>
                      <Copy />
                      {t("shares.copy")}
                    </Button>
                  )}
                  {(l.status === "active" || l.status === "pending" || l.status === "expired") && (
                    <Button
                      size="sm"
                      variant="ghost"
                      aria-pressed={editing?.id === l.id}
                      onClick={() => setEditing(editing?.id === l.id ? null : l)}
                    >
                      <Pencil />
                      {t("shares.change")}
                    </Button>
                  )}
                  <Button size="sm" variant="ghost" onClick={() => void stop(l)}>
                    <Trash2 />
                    {t("shares.revoke")}
                  </Button>
                </span>
              </li>
            ))}
          </ul>
          {list.some((l) => l.status === "pending") && (
            <p className="text-xs text-muted-foreground">{t("shares.pendingHint")}</p>
          )}
          {local && <p className="text-xs text-muted-foreground">{t("shares.localHint")}</p>}
        </section>
      )}
      {album && <Reach albumId={album.albumId} />}
    </>
  );
}

/** What a link to the album shows today. */
function Reach({ albumId }: { albumId: string }) {
  const { t } = useTranslation();
  const reach = useAlbumReach(albumId).data;
  if (!reach) return null;
  return (
    <p className="order-first text-sm text-muted-foreground" data-testid="link-reach">
      {[
        t("shares.reachPhotos", { count: reach.photos }),
        reach.albums > 0 && t("shares.reachAlbums", { count: reach.albums }),
        reach.private > 0 && t("shares.reachPrivate", { count: reach.private }),
        t("shares.reachLater"),
      ]
        .filter(Boolean)
        .join(" ")}
    </p>
  );
}

interface LinkSettings {
  label: string | null;
  expires_at?: string | null;
  password?: string | null;
  allow_download: boolean;
  allow_uploads?: boolean;
  strip_location?: boolean;
}

/** The settings of a new link, or of `link`, whose address stays the same. */
function LinkForm({
  item,
  link,
  date,
  onSave,
  onCancel,
}: {
  item: LinkedItem;
  link: FilesShareLink | null;
  date: (iso: string) => string;
  onSave: (settings: LinkSettings) => Promise<void>;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const album = "albumId" in item ? item : null;
  const [label, setLabel] = useState(link?.label ?? "");
  // `same`: the date the link already has.
  const [expiry, setExpiry] = useState<(typeof EXPIRY)[number] | "same">(
    link?.expires_at ? "same" : "never",
  );
  const [password, setPassword] = useState("");
  const [keep, setKeep] = useState(!!link?.has_password);
  const [download, setDownload] = useState(link?.allow_download ?? true);
  const [uploads, setUploads] = useState(link?.allow_uploads ?? false);
  const [strip, setStrip] = useState(link?.strip_location ?? false);
  const [busy, setBusy] = useState(false);

  const save = async () => {
    setBusy(true);
    try {
      await onSave({
        label: label.trim() || null,
        ...(expiry !== "same" && {
          expires_at:
            expiry === "never"
              ? null
              : new Date(Date.now() + Number(expiry) * 86_400_000).toISOString(),
        }),
        ...((password.trim() || !keep) && { password: password.trim() || null }),
        allow_download: download,
        ...(album && { strip_location: strip }),
        ...(album?.editable && { allow_uploads: uploads }),
      });
      setLabel("");
      setPassword("");
    } catch (e) {
      toast.error(errorMessage(e, t));
    } finally {
      setBusy(false);
    }
  };

  const choice = (
    id: string,
    label: string,
    checked: boolean,
    onChange: (on: boolean) => void,
    hint?: string,
  ) => (
    <div className="flex items-center justify-between gap-3">
      <span className="grid min-w-0">
        <Label variant="choice" htmlFor={id}>
          {label}
        </Label>
        {hint && (
          <span id={`${id}-hint`} className="text-xs text-muted-foreground">
            {hint}
          </span>
        )}
      </span>
      <Switch
        id={id}
        checked={checked}
        onCheckedChange={onChange}
        aria-describedby={hint && `${id}-hint`}
      />
    </div>
  );

  return (
    <form
      className="grid gap-4"
      aria-label={link ? t("shares.changeTitle") : t("shares.create")}
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <div className="grid gap-1.5">
        <Label htmlFor="share-label">{t("shares.label")}</Label>
        <Input
          id="share-label"
          value={label}
          maxLength={80}
          autoComplete="off"
          placeholder={t("shares.labelNone")}
          aria-describedby="share-label-hint"
          onChange={(e) => setLabel(e.target.value)}
        />
        <p id="share-label-hint" className="text-xs text-muted-foreground">
          {t("shares.labelHint")}
        </p>
      </div>
      <div className="grid gap-3 sm:grid-cols-2">
        <div className="grid content-start gap-1.5">
          <Label htmlFor="share-expiry">{t("shares.expires")}</Label>
          <Select value={expiry} onValueChange={(v) => setExpiry(v as typeof expiry)}>
            <SelectTrigger id="share-expiry" className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {link?.expires_at && (
                <SelectItem value="same">
                  {t("shares.until", { date: date(link.expires_at) })}
                </SelectItem>
              )}
              {EXPIRY.map((e) => (
                <SelectItem key={e} value={e}>
                  {e === "never" ? t("shares.never") : t("shares.inDays", { count: Number(e) })}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <div className="grid content-start gap-1.5">
          <Label htmlFor="share-password">{t("shares.password")}</Label>
          <Input
            id="share-password"
            type="password"
            autoComplete="new-password"
            value={password}
            placeholder={keep ? t("shares.passwordKept") : t("shares.passwordNone")}
            onChange={(e) => setPassword(e.target.value)}
          />
          {link?.has_password && (
            <Button
              type="button"
              size="sm"
              variant="ghost"
              className="justify-self-start"
              aria-pressed={!keep}
              onClick={() => setKeep((k) => !k)}
            >
              {t("shares.passwordRemove")}
            </Button>
          )}
        </div>
      </div>
      {choice("share-download", t("shares.allowDownload"), download, setDownload)}
      {album &&
        choice(
          "share-location",
          t("shares.stripLocation"),
          strip,
          setStrip,
          t("shares.stripLocationHint"),
        )}
      {album?.editable &&
        choice(
          "share-uploads",
          t("shares.allowUploads"),
          uploads,
          setUploads,
          t("shares.allowUploadsHint"),
        )}
      <div className="flex gap-2">
        {link && (
          <Button type="button" variant="outline" className="flex-1" onClick={onCancel}>
            {t("shares.cancel")}
          </Button>
        )}
        <Button type="submit" className="flex-1" disabled={busy}>
          {link ? <Check /> : <Link2 />}
          {link ? t("shares.save") : t("shares.create")}
        </Button>
      </div>
    </form>
  );
}
