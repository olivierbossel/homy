import {
  filesDavUrl,
  formatDate,
  useFilesAppPasswordOps,
  useFilesAppPasswords,
  useMe,
} from "@homy/core";
import { KeyRound, Trash2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useLinkOrigin } from "@/components/share/fields";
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
import { errorMessage } from "@/lib/errors";
import { CopyField } from "../settings-ui";

/**
 * Connect a computer: the WebDAV address, the member's email and an app password, so Finder,
 * Windows Explorer or a file manager mounts Files as a drive.
 */
export function MountDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const origin = useLinkOrigin();
  const me = useMe();
  const passwords = useFilesAppPasswords(open);
  const ops = useFilesAppPasswordOps();
  const [name, setName] = useState("");
  const [secret, setSecret] = useState<string | null>(null);
  const url = filesDavUrl(origin);
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        if (!o) {
          setSecret(null);
          onClose();
        }
      }}
    >
      <DialogContent size="lg">
        <DialogHeader>
          <DialogTitle>{t("mount.title")}</DialogTitle>
          <DialogDescription>{t("mount.hint")}</DialogDescription>
        </DialogHeader>
        <div className="grid gap-4 text-sm">
          <div className="grid gap-1.5">
            <Label>{t("mount.address")}</Label>
            <CopyField value={url} />
          </div>
          <div className="grid gap-1.5">
            <Label>{t("mount.user")}</Label>
            <CopyField value={me.data?.user.email ?? ""} />
          </div>
          <ul className="grid list-disc gap-1 pl-5 text-muted-foreground">
            <li>{t("mount.mac")}</li>
            <li>{t("mount.windows")}</li>
            <li>{t("mount.linux")}</li>
          </ul>
          <form
            className="flex flex-wrap items-end gap-2"
            onSubmit={async (e) => {
              e.preventDefault();
              if (!name.trim()) return;
              try {
                const made = await ops.create(name.trim());
                setSecret(made.secret);
                setName("");
              } catch (err) {
                toast.error(errorMessage(err, t));
              }
            }}
          >
            <div className="grid flex-1 gap-1.5">
              <Label htmlFor="mount-name">{t("mount.passwordFor")}</Label>
              <Input
                id="mount-name"
                value={name}
                placeholder={t("mount.passwordPlaceholder")}
                onChange={(e) => setName(e.target.value)}
              />
            </div>
            <Button type="submit" disabled={!name.trim()}>
              <KeyRound />
              {t("mount.create")}
            </Button>
          </form>
          {secret && (
            <div className="grid gap-1.5">
              <p className="font-medium text-brand">{t("mount.created")}</p>
              <CopyField value={secret} />
            </div>
          )}
          {!!passwords.data?.length && (
            <ul className="grid gap-1.5" aria-label={t("mount.passwords")}>
              {passwords.data.map((p) => (
                <li
                  key={p.id}
                  className="flex items-center gap-2 rounded-lg bg-secondary/60 px-3 py-1.5"
                >
                  <span className="min-w-0 flex-1 truncate">{p.name}</span>
                  <span className="text-xs text-muted-foreground">
                    {p.last_used_at
                      ? t("mount.used", { date: formatDate(p.last_used_at, i18n.language) })
                      : t("mount.unused")}
                  </span>
                  <Button
                    size="icon"
                    variant="destructive-ghost"
                    aria-label={t("mount.revoke", { name: p.name })}
                    onClick={() =>
                      void ops.revoke(p.id).catch((err) => toast.error(errorMessage(err, t)))
                    }
                  >
                    <Trash2 />
                  </Button>
                </li>
              ))}
            </ul>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}
