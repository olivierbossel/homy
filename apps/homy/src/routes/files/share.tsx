import {
  type FilesShareLink,
  shareUrl,
  useFilesShareOps,
  useFilesShares,
  useShareBase,
} from "@homy/core";
import { Check, Copy, Link2, Lock, Trash2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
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

/**
 * Share a file or a folder by link: make a link (expiry, password, downloads), copy it, and
 * stop the links it already has.
 */
export function ShareDialog({
  item,
  onClose,
  date,
}: {
  item: { path: string; name: string } | null;
  onClose: () => void;
  date: (iso: string) => string;
}) {
  const { t } = useTranslation();
  const links = useFilesShares(item?.path, false, !!item);
  const ops = useFilesShareOps();
  const copy = useCopyLink();
  const [expiry, setExpiry] = useState<(typeof EXPIRY)[number]>("never");
  const [password, setPassword] = useState("");
  const [download, setDownload] = useState(true);
  const [busy, setBusy] = useState(false);
  const [made, setMade] = useState<string | null>(null);

  const create = async () => {
    if (!item) return;
    setBusy(true);
    try {
      const link = await ops.create({
        path: item.path,
        expires_at:
          expiry === "never"
            ? null
            : new Date(Date.now() + Number(expiry) * 86_400_000).toISOString(),
        password: password.trim() || null,
        allow_download: download,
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
  const list = links.data ?? [];
  const live = list.filter((l) => l.status !== "revoked");
  const local = live.some((l) => !l.url);

  return (
    <Dialog
      open={!!item}
      onOpenChange={(o) => {
        if (!o) {
          setMade(null);
          onClose();
        }
      }}
    >
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>{t("shares.title", { name: item?.name })}</DialogTitle>
          <DialogDescription>{t("shares.hint")}</DialogDescription>
        </DialogHeader>
        <div className="grid gap-4">
          <div className="grid gap-3 sm:grid-cols-2">
            <div className="grid gap-1.5">
              <Label htmlFor="share-expiry">{t("shares.expires")}</Label>
              <Select value={expiry} onValueChange={(v) => setExpiry(v as typeof expiry)}>
                <SelectTrigger id="share-expiry" className="w-full">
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
              <Label htmlFor="share-password">{t("shares.password")}</Label>
              <Input
                id="share-password"
                type="password"
                autoComplete="new-password"
                value={password}
                placeholder={t("shares.passwordNone")}
                onChange={(e) => setPassword(e.target.value)}
              />
            </div>
          </div>
          <div className="flex items-center justify-between gap-3">
            <Label variant="choice" htmlFor="share-download">
              {t("shares.allowDownload")}
            </Label>
            <Switch id="share-download" checked={download} onCheckedChange={setDownload} />
          </div>
          <Button onClick={() => void create()} disabled={busy || !item}>
            <Link2 />
            {t("shares.create")}
          </Button>

          {live.length > 0 && (
            <section aria-label={t("shares.existing")} className="grid gap-2">
              <h3 className="text-sm font-medium">{t("shares.existing")}</h3>
              <ul className="grid gap-1.5" data-testid="share-links">
                {live.map((l) => (
                  <li
                    key={l.id}
                    className="flex flex-wrap items-center gap-2 rounded-lg bg-secondary/60 px-3 py-2 text-sm"
                  >
                    <span className="grid min-w-0 flex-1">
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
                      <span className="truncate text-xs text-muted-foreground">
                        {l.expires_at
                          ? t("shares.until", { date: date(l.expires_at) })
                          : t("shares.noExpiry")}
                        {" · "}
                        {t("shares.views", { count: l.views })}
                        {!l.allow_download && ` · ${t("shares.viewOnly")}`}
                      </span>
                    </span>
                    {l.status === "active" && (
                      <Button size="sm" variant="outline" onClick={() => void copy(l)}>
                        <Copy />
                        {t("shares.copy")}
                      </Button>
                    )}
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={() =>
                        void ops
                          .revoke(l.id)
                          .then(() => toast.success(t("shares.revoked")))
                          .catch((e) => toast.error(errorMessage(e, t)))
                      }
                    >
                      <Trash2 />
                      {t("shares.revoke")}
                    </Button>
                  </li>
                ))}
              </ul>
              {list.some((l) => l.status === "pending") && (
                <p className="text-xs text-muted-foreground">{t("shares.pendingHint")}</p>
              )}
              {local && <p className="text-xs text-muted-foreground">{t("shares.localHint")}</p>}
            </section>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
