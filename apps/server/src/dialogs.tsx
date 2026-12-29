import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Toggle } from "@/components/settings-fields";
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
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { attempt } from "./app";
import { FolderField, ListenField, PortField, useFolder, usePort } from "./fields";
import { native, type Options } from "./native";

type Close = { open: boolean; onClose: () => void };

export function OptionsDialog({
  open,
  options,
  onClose,
  onSaved,
}: Close & { options: Options; onSaved: () => Promise<void> }) {
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="md">
        <OptionsForm options={options} onClose={onClose} onSaved={onSaved} />
      </DialogContent>
    </Dialog>
  );
}

function OptionsForm({
  options,
  onClose,
  onSaved,
}: {
  options: Options;
  onClose: () => void;
  onSaved: () => Promise<void>;
}) {
  const { t } = useTranslation();
  const nameId = useId();
  const [draft, setDraft] = useState(options);
  const set = (part: Partial<Options>) => setDraft((d) => ({ ...d, ...part }));
  const folder = useFolder(draft.data_dir);
  const port = usePort(options.port);
  const [login, setLogin] = useState<boolean | null>(null);
  const [pending, setPending] = useState(false);
  useEffect(() => {
    native.opensAtLogin().then(setLogin, () => {});
  }, []);

  const moved = draft.data_dir !== options.data_dir;
  // The folder and the port in use are fine as they are, even when something is wrong with them.
  const usable = port.port === options.port && port.valid ? options.port : port.value;
  const ready = usable !== null && (!moved || folder.ok) && !pending;
  const save = async () => {
    if (usable === null) return;
    setPending(true);
    const saved = await attempt(t, () => native.save({ ...draft, port: usable }));
    setPending(false);
    if (!saved) return;
    await onSaved();
    onClose();
  };

  return (
    <form
      className="contents"
      onSubmit={(e) => {
        e.preventDefault();
        if (ready) void save();
      }}
    >
      <DialogHeader>
        <DialogTitle>{t("serverApp.options")}</DialogTitle>
        <DialogDescription>{t("serverApp.optionsHint")}</DialogDescription>
      </DialogHeader>
      <DialogBody className="grid gap-6">
        <ListenField value={draft.listen} onChange={(listen) => set({ listen })} />
        <PortField field={port} />
        <Toggle
          label={t("serverApp.tunnel")}
          hint={t("serverApp.tunnelHint")}
          checked={draft.tunnel}
          disabled={pending}
          onChange={(tunnel) => set({ tunnel })}
        />
        <Toggle
          label={t("serverApp.discovery")}
          hint={t("serverApp.discoveryHint")}
          checked={draft.discovery}
          disabled={pending}
          onChange={(discovery) => set({ discovery })}
        />
        <div className="grid gap-2">
          <Label htmlFor={nameId}>{t("serverApp.name")}</Label>
          <Input
            id={nameId}
            maxLength={60}
            value={draft.name}
            aria-describedby={`${nameId}-hint`}
            onChange={(e) => set({ name: e.target.value })}
          />
          <p id={`${nameId}-hint`} className="text-xs text-muted-foreground">
            {t("serverApp.nameHint")}
          </p>
        </div>
        {login !== null && (
          // The system's own setting: it changes at once.
          <Toggle
            label={t("serverApp.login")}
            hint={t("serverApp.loginHint")}
            checked={login}
            disabled={pending}
            onChange={async (on) => {
              if (await attempt(t, () => native.setOpensAtLogin(on))) setLogin(on);
            }}
          />
        )}
        <FolderField
          path={draft.data_dir}
          folder={moved ? folder.folder : null}
          onChange={(data_dir) => set({ data_dir })}
        />
        {moved && <p className="text-sm">{t("serverApp.folderChange")}</p>}
      </DialogBody>
      <DialogFooter>
        <Button type="button" variant="outline" disabled={pending} onClick={onClose}>
          {t("serverApp.cancel")}
        </Button>
        <Button type="submit" disabled={!ready}>
          {t("serverApp.save")}
        </Button>
      </DialogFooter>
    </form>
  );
}

export function LogsDialog({ open, onClose }: Close) {
  const { t } = useTranslation();
  const [lines, setLines] = useState<string[]>([]);
  useEffect(() => {
    if (!open) return;
    const read = () => void native.logs().then(setLines);
    read();
    const timer = setInterval(read, 2000);
    return () => clearInterval(timer);
  }, [open]);
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="lg">
        <DialogHeader>
          <DialogTitle>{t("serverApp.logs")}</DialogTitle>
          <DialogDescription>{t("serverApp.logsHint")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          <pre className="font-mono text-xs break-words whitespace-pre-wrap">
            {lines.length ? lines.join("\n") : t("serverApp.logsEmpty")}
          </pre>
        </DialogBody>
        <DialogFooter>
          <Button
            variant="outline"
            disabled={!lines.length}
            onClick={() =>
              attempt(t, async () => {
                await navigator.clipboard.writeText(lines.join("\n"));
                toast.success(t("serverApp.copied"));
              })
            }
          >
            {t("serverApp.copyLogs")}
          </Button>
          <Button onClick={onClose}>{t("serverApp.close")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

export function RestoreDialog({ file, onClose }: { file: string | null; onClose: () => void }) {
  const { t } = useTranslation();
  const [pending, setPending] = useState(false);
  // Its name stays while the dialog leaves.
  const [name, setName] = useState("");
  useEffect(() => {
    if (file) setName(file.split(/[\\/]/).pop() ?? file);
  }, [file]);
  const restore = async () => {
    if (!file) return;
    setPending(true);
    try {
      await native.restore(file);
      toast.success(t("serverApp.restoreDone"));
    } catch (e) {
      toast.error(t("serverApp.restoreFailed", { message: String(e) }));
    }
    setPending(false);
    onClose();
  };
  return (
    <Dialog open={!!file} onOpenChange={(o) => !o && !pending && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("serverApp.restoreTitle")}</DialogTitle>
          <DialogDescription className="break-words">
            {pending ? t("serverApp.restoreRunning") : t("serverApp.restoreBody", { file: name })}
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" disabled={pending} onClick={onClose}>
            {t("serverApp.cancel")}
          </Button>
          <Button variant="destructive" disabled={pending} onClick={restore}>
            {t("serverApp.restoreConfirm")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
