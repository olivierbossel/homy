import { formatBytes, formatDate } from "@homy/core";
import {
  DatabaseBackup,
  FileDown,
  FileUp,
  FolderOpen,
  Loader2,
  RotateCcw,
  ShieldCheck,
  Trash2,
  Undo2,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { attempt } from "./app";
import { RestoreDialog } from "./dialogs";
import { type Backup, type Backups, native, type Status } from "./native";

const two = (n: number) => String(n).padStart(2, "0");

/** `homy-2026-12-30-1405.tar.gz`, in the local time, as the person sees it. */
function fileName(d = new Date()) {
  const day = `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
  return `homy-${day}-${two(d.getHours())}${two(d.getMinutes())}${two(d.getSeconds())}.tar.gz`;
}

const when = (backup: Backup, locale: string) =>
  formatDate(backup.created_at, locale, { dateStyle: "long", timeStyle: "short" });

export function BackupsDialog({
  open,
  status,
  onClose,
}: {
  open: boolean;
  status: Status;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const [found, setFound] = useState<Backups | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [checking, setChecking] = useState<string | null>(null);
  const [restoring, setRestoring] = useState<{ file: string; dataOnly: boolean } | null>(null);
  const [deleting, setDeleting] = useState<Backup | null>(null);
  const running = status.phase === "running";
  const busy = status.backing_up;

  const load = useCallback(async () => {
    try {
      setFound(await native.backups());
      setProblem(null);
    } catch (e) {
      setProblem(String(e));
    }
  }, []);
  // Read again once a backup is done.
  useEffect(() => {
    if (open && !busy) void load();
  }, [open, busy, load]);

  const setFolder = async (backup_folder: string | null) => {
    const saved = await attempt(t, async () =>
      native.setSettings({ ...(await native.settings()), backup_folder }),
    );
    if (saved) await load();
  };
  const save = async () => {
    const file = await native.pickBackupTarget(fileName());
    if (file) await attempt(t, () => native.backup(file));
  };
  const check = async (backup: Backup) => {
    setChecking(backup.file);
    try {
      await native.checkBackup(backup.file);
      toast.success(t("serverApp.checkGood", { date: when(backup, i18n.language) }));
    } catch (e) {
      toast.error(t("serverApp.checkBad", { message: String(e) }));
    }
    setChecking(null);
  };

  const actions = (backup: Backup): ItemActions => [
    {
      label: t("serverApp.check"),
      icon: ShieldCheck,
      disabled: checking !== null,
      onSelect: () => void check(backup),
    },
    {
      label: t("serverApp.restoreThis"),
      icon: Undo2,
      disabled: busy || status.phase === "starting" || status.phase === "stopping",
      onSelect: () =>
        setRestoring({ file: backup.file, dataOnly: backup.kind === "before_update" }),
    },
    {
      label: t("serverApp.delete"),
      icon: Trash2,
      destructive: true,
      separated: true,
      disabled: checking === backup.file,
      onSelect: () => setDeleting(backup),
    },
  ];

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="lg">
        <DialogHeader>
          <DialogTitle>{t("serverApp.backups")}</DialogTitle>
          <DialogDescription>{t("serverApp.backupsHint")}</DialogDescription>
        </DialogHeader>
        <DialogBody className="grid content-start gap-6">
          <div className="grid gap-3">
            <Button
              className="justify-self-start"
              disabled={!running || busy || !found || found.missing}
              onClick={() => attempt(t, () => native.backUpNow(fileName()))}
            >
              {busy ? (
                <Loader2 className="animate-spin motion-reduce:animate-none" />
              ) : (
                <DatabaseBackup />
              )}
              {t(busy ? "serverApp.backingUp" : "serverApp.backUpNow")}
            </Button>
            {!running && (
              <p className="text-sm text-muted-foreground">{t("serverApp.backupNeedsServer")}</p>
            )}
          </div>

          {found && (
            <section className="grid gap-2">
              <h3 className="text-sm font-medium">{t("serverApp.backupFolder")}</h3>
              <p
                className="rounded-xl bg-muted px-4 py-3 text-sm break-all"
                data-testid="backup-folder"
              >
                {found.folder}
              </p>
              {(found.missing || found.same_disk) && (
                <p className="text-sm text-muted-foreground">
                  {t(found.missing ? "serverApp.backupFolderMissing" : "serverApp.sameDisk")}
                </p>
              )}
              <div className="flex flex-wrap gap-3">
                <Button
                  variant="outline"
                  onClick={async () => {
                    const folder = await native.pickFolder(found.folder);
                    if (folder) await setFolder(folder);
                  }}
                >
                  <FolderOpen />
                  {t("serverApp.chooseFolder")}
                </Button>
                {!found.usual && (
                  <Button variant="ghost" onClick={() => setFolder(null)}>
                    <RotateCcw />
                    {t("serverApp.usualFolder")}
                  </Button>
                )}
              </div>
            </section>
          )}

          <section className="grid gap-2">
            <h3 className="text-sm font-medium">{t("serverApp.backupList")}</h3>
            {problem && (
              <p role="alert" className="text-sm">
                {t("serverApp.problem", { message: problem })}
              </p>
            )}
            {found?.list.length === 0 && (
              <p className="text-sm text-muted-foreground">{t("serverApp.noBackups")}</p>
            )}
            <ul className="grid gap-2">
              {found?.list.map((backup) => {
                const date = when(backup, i18n.language);
                return (
                  <ItemMenu key={backup.file} actions={actions(backup)}>
                    <li className="flex items-center justify-between gap-3 rounded-xl border px-4 py-2">
                      <div className="min-w-0">
                        <p className="text-sm">{date}</p>
                        <p className="text-xs text-muted-foreground">
                          {[
                            formatBytes(backup.bytes, i18n.language),
                            backup.version && `Homy ${backup.version}`,
                            backup.kind === "before_update" && t("serverApp.beforeUpdate"),
                          ]
                            .filter(Boolean)
                            .join(" · ")}
                        </p>
                      </div>
                      {checking === backup.file ? (
                        <p
                          role="status"
                          className="flex items-center gap-2 text-sm text-muted-foreground"
                        >
                          <Loader2 className="size-4 animate-spin motion-reduce:animate-none" />
                          {t("serverApp.checking")}
                        </p>
                      ) : (
                        <ItemMenuButton
                          className="size-(--control)"
                          actions={actions(backup)}
                          label={t("serverApp.backupActions", { date })}
                        />
                      )}
                    </li>
                  </ItemMenu>
                );
              })}
            </ul>
          </section>

          <section className="grid gap-2">
            <h3 className="text-sm font-medium">{t("serverApp.elsewhere")}</h3>
            <div className="flex flex-wrap gap-3">
              <Button variant="outline" disabled={!running || busy} onClick={save}>
                <FileDown />
                {t("serverApp.backup")}
              </Button>
              <Button
                variant="outline"
                disabled={busy || status.phase === "starting" || status.phase === "stopping"}
                onClick={async () => {
                  const file = await native.pickBackup();
                  if (file) setRestoring({ file, dataOnly: file.endsWith(".dump") });
                }}
              >
                <FileUp />
                {t("serverApp.restore")}
              </Button>
            </div>
          </section>
        </DialogBody>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            {t("serverApp.close")}
          </Button>
        </DialogFooter>
        <RestoreDialog
          file={restoring?.file ?? null}
          dataOnly={!!restoring?.dataOnly}
          onClose={() => setRestoring(null)}
        />
        <DeleteDialog
          backup={deleting}
          onClose={() => setDeleting(null)}
          onDeleted={load}
          locale={i18n.language}
        />
      </DialogContent>
    </Dialog>
  );
}

function DeleteDialog({
  backup,
  locale,
  onClose,
  onDeleted,
}: {
  backup: Backup | null;
  locale: string;
  onClose: () => void;
  onDeleted: () => Promise<void>;
}) {
  const { t } = useTranslation();
  // Its date stays while the dialog leaves.
  const [date, setDate] = useState("");
  useEffect(() => {
    if (backup) setDate(when(backup, locale));
  }, [backup, locale]);
  return (
    <Dialog open={!!backup} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("serverApp.deleteTitle")}</DialogTitle>
          <DialogDescription>{t("serverApp.deleteBody", { date })}</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            {t("serverApp.cancel")}
          </Button>
          <Button
            variant="destructive"
            onClick={async () => {
              if (backup) await attempt(t, () => native.deleteBackup(backup.file));
              onClose();
              await onDeleted();
            }}
          >
            {t("serverApp.delete")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
