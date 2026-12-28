import {
  davUrl,
  formatDate,
  useCalendarDevice,
  useCalendarDeviceStatus,
  useConnectContactsDevice,
  useContactsAppPasswords,
  useContactsDeviceOffer,
  useContactsOnDevice,
  useCreateContactsAppPassword,
  useDisconnectContactsDevice,
  useMe,
  useRevokeContactsAppPassword,
  useSession,
} from "@homy/core";
import { Check, KeyRound, Loader2, RefreshCw, Trash2, UserPlus, X } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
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
import { Separator } from "@/components/ui/separator";
import { errorMessage } from "@/lib/errors";
import { deviceStorage } from "@/platform/storage";
import { CopyField, useDeviceName } from "../calendar/sync";

/** CardDAV details and app passwords, and this device. */
export function SyncDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="lg">
        <DialogHeader>
          <DialogTitle>{t("contacts.sync.title")}</DialogTitle>
          <DialogDescription>{t("contacts.sync.description")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          {open && (
            <>
              <ThisDeviceSection />
              <DevicesSection />
            </>
          )}
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}

function DevicesSection() {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const server = useSession((s) => s.serverUrl) ?? window.location.origin;
  const email = useMe().data?.user.email ?? "";
  const list = useContactsAppPasswords();
  const create = useCreateContactsAppPassword();
  const revoke = useRevokeContactsAppPassword();
  const [name, setName] = useState("");
  const [secret, setSecret] = useState<string | null>(null);
  const onError = (e: unknown) => toast.error(errorMessage(e, t));

  return (
    <section className="grid gap-4" aria-labelledby={`${ids}-devices`}>
      <h3 id={`${ids}-devices`} className="text-sm font-medium">
        {t("contacts.sync.devices")}
      </h3>
      <CopyField label={t("calendar.sync.server")} value={davUrl(server)} mono />
      <CopyField label={t("calendar.sync.username")} value={email} />
      {secret ? (
        <div className="grid gap-1.5">
          <CopyField label={t("calendar.sync.password")} value={secret} mono />
          <p className="text-sm text-muted-foreground">{t("calendar.sync.once")}</p>
        </div>
      ) : (
        <form
          className="grid gap-1.5"
          onSubmit={(e) => {
            e.preventDefault();
            if (!name.trim()) return;
            create.mutate(name.trim(), {
              onSuccess: (r) => {
                setSecret(r.secret);
                setName("");
                toast.success(t("calendar.sync.created"));
              },
              onError,
            });
          }}
        >
          <Label htmlFor={`${ids}-name`}>{t("calendar.sync.deviceName")}</Label>
          <div className="flex gap-2">
            <Input
              id={`${ids}-name`}
              value={name}
              placeholder={t("calendar.sync.devicePlaceholder")}
              onChange={(e) => setName(e.target.value)}
              className="h-11 rounded-xl"
            />
            <Button
              type="submit"
              className="h-11 shrink-0 rounded-full px-4"
              disabled={!name.trim() || create.isPending}
            >
              {create.isPending ? <Loader2 className="animate-spin" /> : <KeyRound />}
              {t("calendar.sync.createPassword")}
            </Button>
          </div>
          <p className="text-xs text-muted-foreground">{t("calendar.sync.passwordHint")}</p>
        </form>
      )}
      <div className="grid gap-2">
        <h4 className="text-sm text-muted-foreground">{t("calendar.sync.passwords")}</h4>
        {list.data && list.data.length === 0 && (
          <p className="text-sm text-muted-foreground">{t("calendar.sync.none")}</p>
        )}
        <ul className="grid gap-1">
          {list.data?.map((p) => (
            <li
              key={p.id}
              data-testid="app-password"
              className="flex items-center gap-3 rounded-xl bg-muted/50 py-1.5 pr-1.5 pl-3"
            >
              <KeyRound className="size-4 text-muted-foreground" aria-hidden />
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm">{p.name}</p>
                <p className="text-xs text-muted-foreground">
                  <span className="font-mono">{p.prefix}…</span> ·{" "}
                  {p.last_used_at
                    ? t("calendar.sync.lastUsed", {
                        date: formatDate(p.last_used_at, i18n.language),
                      })
                    : t("calendar.sync.neverUsed")}
                </p>
              </div>
              <Button
                variant="ghost"
                size="icon"
                className="size-(--control-sm) rounded-full text-destructive hover:text-destructive"
                aria-label={t("calendar.sync.revokeLabel", { name: p.name })}
                disabled={revoke.isPending}
                onClick={() =>
                  revoke.mutate(p.id, {
                    onSuccess: () => toast.success(t("calendar.sync.revoked")),
                    onError,
                  })
                }
              >
                <Trash2 />
              </Button>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}

/** Add contacts to the device the app runs on, or show that they are. */
function useAddHere() {
  const { t } = useTranslation();
  const device = useCalendarDevice();
  const connect = useConnectContactsDevice();
  const add = () =>
    connect.mutate(undefined, {
      onSuccess: () =>
        toast.success(
          t(device?.kind === "apple" ? "contacts.device.opened" : "contacts.device.added"),
        ),
      onError: (e) =>
        toast.error(
          String(e).includes("permission") ? t("contacts.device.permission") : errorMessage(e, t),
        ),
    });
  return { add, pending: connect.isPending };
}

function ThisDeviceSection() {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const device = useCalendarDevice();
  const name = useDeviceName(device);
  const status = useCalendarDeviceStatus();
  const here = useContactsOnDevice();
  const disconnect = useDisconnectContactsDevice();
  const { add, pending } = useAddHere();
  if (!device) return null;
  const connected = device.kind === "android" && here;

  return (
    <>
      <section className="grid gap-3" aria-labelledby={`${ids}-here`} data-testid="this-device">
        <h3 id={`${ids}-here`} className="text-sm font-medium">
          {t("contacts.device.title")}
        </h3>
        {connected ? (
          <div className="grid gap-3">
            <p className="flex items-center gap-2 text-sm">
              <Check className="size-4 text-primary" aria-hidden />
              {t("contacts.device.connected")}
              <span className="text-muted-foreground">
                {status.data?.lastSync
                  ? t("contacts.device.lastSync", {
                      date: formatDate(status.data.lastSync, i18n.language),
                    })
                  : t("contacts.device.connectedHint", { account: status.data?.account ?? "" })}
              </span>
            </p>
            <div className="flex flex-wrap gap-2">
              <Button
                variant="outline"
                className="rounded-full"
                onClick={() => void device.sync().then(() => status.refetch())}
              >
                <RefreshCw />
                {t("contacts.device.syncNow")}
              </Button>
              <Button
                variant="ghost"
                className="rounded-full text-destructive hover:text-destructive"
                disabled={disconnect.isPending}
                onClick={() =>
                  disconnect.mutate(undefined, {
                    onSuccess: () => toast.success(t("contacts.device.removed")),
                    onError: (e) => toast.error(errorMessage(e, t)),
                  })
                }
              >
                {t("contacts.device.remove")}
              </Button>
            </div>
          </div>
        ) : (
          <div className="grid gap-2">
            <p className="text-sm text-muted-foreground">
              {t(
                device.kind === "apple"
                  ? "contacts.device.appleHint"
                  : "contacts.device.androidHint",
              )}
            </p>
            <Button className="h-11 w-fit rounded-full px-5" disabled={pending} onClick={add}>
              {pending ? <Loader2 className="animate-spin" /> : <UserPlus />}
              {t("contacts.device.addTo", { device: name })}
            </Button>
          </div>
        )}
      </section>
      <Separator />
    </>
  );
}

/** On Apple devices one profile carries calendars and contacts: one dismissal hides both offers. */
function dismissKey(kind: "android" | "apple" | undefined) {
  return kind === "apple" ? "homy.calendarDeviceOffer" : "homy.contactsDeviceOffer";
}

/** On the Contacts page, once: add Homy contacts to this device. */
export function DeviceOffer() {
  const { t } = useTranslation();
  const device = useCalendarDevice();
  const name = useDeviceName(device);
  const offer = useContactsDeviceOffer();
  const key = dismissKey(device?.kind);
  const [dismissed, setDismissed] = useState(() => deviceStorage.getItem(key) === "1");
  const { add, pending } = useAddHere();
  if (!offer || dismissed || !name || deviceStorage.getItem(key) === "1") return null;
  const dismiss = () => {
    deviceStorage.setItem(key, "1");
    setDismissed(true);
  };
  return (
    <section className="panel relative grid gap-3 p-(--panel-pad)" data-testid="device-offer">
      <Button
        variant="ghost"
        size="icon"
        className="absolute top-3 right-3 size-(--control-sm) rounded-full"
        aria-label={t("contacts.device.dismiss")}
        onClick={dismiss}
      >
        <X />
      </Button>
      <div className="grid gap-1 pr-8">
        <h2 className="font-medium">{t("contacts.device.offer", { device: name })}</h2>
        <p className="text-sm text-muted-foreground">
          {t("contacts.device.offerHint", { device: name })}
        </p>
      </div>
      <div className="flex flex-wrap gap-2">
        <Button
          className="h-11 rounded-full px-5"
          disabled={pending}
          onClick={() => {
            add();
            dismiss();
          }}
        >
          {pending ? <Loader2 className="animate-spin" /> : <UserPlus />}
          {t("contacts.device.add")}
        </Button>
        <Button variant="ghost" className="h-11 rounded-full px-5" onClick={dismiss}>
          {t("contacts.device.dismiss")}
        </Button>
      </div>
    </section>
  );
}
