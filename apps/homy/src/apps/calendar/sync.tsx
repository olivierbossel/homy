import {
  type CalendarDeviceAdapter,
  davUrl,
  feedUrl,
  formatDate,
  useAppPasswords,
  useCalendarDevice,
  useCalendarDeviceOffer,
  useCalendarDeviceStatus,
  useCalendarFeed,
  useConnectCalendarDevice,
  useCreateAppPassword,
  useDisconnectCalendarDevice,
  useMe,
  useRevokeAppPassword,
  useRevokeFeed,
  useRotateFeed,
  useSession,
} from "@homy/core";
import { CalendarPlus, Check, Copy, KeyRound, Loader2, RefreshCw, Trash2, X } from "lucide-react";
import { useEffect, useId, useState } from "react";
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

function useCopy() {
  const { t } = useTranslation();
  return async (text: string) => {
    await navigator.clipboard.writeText(text);
    toast.success(t("calendar.sync.copied"));
  };
}

/** A read-only value with a copy button. */
export function CopyField({
  label,
  value,
  mono,
}: {
  label: string;
  value: string;
  mono?: boolean;
}) {
  const { t } = useTranslation();
  const id = useId();
  const copy = useCopy();
  return (
    <div className="grid gap-1.5">
      <Label htmlFor={id}>{label}</Label>
      <div className="flex gap-2">
        <Input
          id={id}
          readOnly
          value={value}
          className={mono ? "h-11 rounded-xl font-mono text-xs" : "h-11 rounded-xl"}
          onFocus={(e) => e.target.select()}
        />
        <Button
          type="button"
          variant="outline"
          className="h-11 shrink-0 rounded-full px-4"
          aria-label={`${t("calendar.sync.copy")} ${label}`}
          onClick={() => copy(value)}
        >
          <Copy />
          <span className="max-sm:sr-only">{t("calendar.sync.copy")}</span>
        </Button>
      </div>
    </div>
  );
}

/** CalDAV details and app passwords, then the read-only subscription link. */
export function SyncDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="lg">
        <DialogHeader>
          <DialogTitle>{t("calendar.sync.title")}</DialogTitle>
          <DialogDescription>{t("calendar.sync.description")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          {open && (
            <>
              <ThisDeviceSection />
              <DevicesSection />
              <Separator />
              <FeedSection />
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
  const list = useAppPasswords();
  const create = useCreateAppPassword();
  const revoke = useRevokeAppPassword();
  const [name, setName] = useState("");
  const [secret, setSecret] = useState<string | null>(null);
  const onError = (e: unknown) => toast.error(errorMessage(e, t));

  return (
    <section className="grid gap-4" aria-labelledby={`${ids}-devices`}>
      <h3 id={`${ids}-devices`} className="text-sm font-medium">
        {t("calendar.sync.devices")}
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

function FeedSection() {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const server = useSession((s) => s.serverUrl) ?? "";
  const status = useCalendarFeed();
  const rotate = useRotateFeed();
  const revoke = useRevokeFeed();
  const [url, setUrl] = useState<string | null>(null);
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const active = status.data?.active;
  useEffect(() => () => setUrl(null), []);

  return (
    <section className="grid gap-3" aria-labelledby={`${ids}-feed`}>
      <h3 id={`${ids}-feed`} className="text-sm font-medium">
        {t("calendar.sync.link")}
      </h3>
      <p className="text-sm text-muted-foreground">{t("calendar.feed.description")}</p>
      {url ? (
        <div className="grid gap-1.5">
          <CopyField label={t("calendar.feed.title")} value={url} mono />
          <p className="text-sm text-muted-foreground">{t("calendar.feed.once")}</p>
        </div>
      ) : (
        <p className="text-sm text-muted-foreground">
          {active && status.data?.created_at
            ? t("calendar.feed.active", {
                date: formatDate(status.data.created_at, i18n.language),
              })
            : t("calendar.feed.inactive")}
        </p>
      )}
      <div className="flex flex-wrap justify-end gap-2">
        {active && (
          <Button
            variant="ghost"
            className="rounded-full text-destructive hover:text-destructive"
            disabled={revoke.isPending}
            onClick={() => revoke.mutate(undefined, { onSuccess: () => setUrl(null), onError })}
          >
            {t("calendar.feed.revoke")}
          </Button>
        )}
        <Button
          className="rounded-full"
          variant="outline"
          disabled={rotate.isPending}
          onClick={() =>
            rotate.mutate(undefined, {
              onSuccess: (r) => setUrl(feedUrl(server, r.token)),
              onError,
            })
          }
        >
          {rotate.isPending && <Loader2 className="animate-spin" />}
          {active ? t("calendar.feed.rotate") : t("calendar.feed.create")}
        </Button>
      </div>
    </section>
  );
}

// ---------------------------------------------------------------- this device

export function useDeviceName(device: CalendarDeviceAdapter | null) {
  const [name, setName] = useState("");
  useEffect(() => {
    void device?.name().then(setName);
  }, [device]);
  return name;
}

/** Add calendars to the device the app runs on, or show that they are. */
function useAddHere() {
  const { t } = useTranslation();
  const device = useCalendarDevice();
  const connect = useConnectCalendarDevice();
  const add = () =>
    connect.mutate(undefined, {
      onSuccess: () =>
        toast.success(
          t(device?.kind === "apple" ? "calendar.device.opened" : "calendar.device.added"),
        ),
      onError: (e) =>
        toast.error(
          String(e).includes("permission") ? t("calendar.device.permission") : errorMessage(e, t),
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
  const disconnect = useDisconnectCalendarDevice();
  const { add, pending } = useAddHere();
  if (!device) return null;
  // An account from before contacts sync has no flags: it syncs calendars.
  const connected =
    device.kind === "android" && status.data?.connected && status.data.calendars !== false;

  return (
    <>
      <section className="grid gap-3" aria-labelledby={`${ids}-here`} data-testid="this-device">
        <h3 id={`${ids}-here`} className="text-sm font-medium">
          {t("calendar.device.title")}
        </h3>
        {connected ? (
          <div className="grid gap-3">
            <p className="flex items-center gap-2 text-sm">
              <Check className="size-4 text-primary" aria-hidden />
              {t("calendar.device.connected")}
              <span className="text-muted-foreground">
                {status.data?.lastSync
                  ? t("calendar.device.lastSync", {
                      date: formatDate(status.data.lastSync, i18n.language),
                    })
                  : t("calendar.device.connectedHint", { account: status.data?.account ?? "" })}
              </span>
            </p>
            <div className="flex flex-wrap gap-2">
              <Button
                variant="outline"
                className="rounded-full"
                onClick={() => void device.sync().then(() => status.refetch())}
              >
                <RefreshCw />
                {t("calendar.device.syncNow")}
              </Button>
              <Button
                variant="ghost"
                className="rounded-full text-destructive hover:text-destructive"
                disabled={disconnect.isPending}
                onClick={() =>
                  disconnect.mutate(undefined, {
                    onSuccess: () => toast.success(t("calendar.device.removed")),
                  })
                }
              >
                {t("calendar.device.remove")}
              </Button>
            </div>
          </div>
        ) : (
          <div className="grid gap-2">
            <p className="text-sm text-muted-foreground">
              {t(
                device.kind === "apple"
                  ? "calendar.device.appleHint"
                  : "calendar.device.androidHint",
              )}
            </p>
            <Button className="h-11 w-fit rounded-full px-5" disabled={pending} onClick={add}>
              {pending ? <Loader2 className="animate-spin" /> : <CalendarPlus />}
              {t("calendar.device.addTo", { device: name })}
            </Button>
          </div>
        )}
      </section>
      <Separator />
    </>
  );
}

const DISMISSED = "homy.calendarDeviceOffer";

/** On the Calendar page, once: add Homy calendars to this device. */
export function DeviceOffer() {
  const { t } = useTranslation();
  const device = useCalendarDevice();
  const name = useDeviceName(device);
  const offer = useCalendarDeviceOffer();
  const [dismissed, setDismissed] = useState(() => deviceStorage.getItem(DISMISSED) === "1");
  const { add, pending } = useAddHere();
  if (!offer || dismissed || !name) return null;
  const dismiss = () => {
    deviceStorage.setItem(DISMISSED, "1");
    setDismissed(true);
  };
  return (
    <section className="panel relative grid gap-3 p-(--panel-pad)" data-testid="device-offer">
      <Button
        variant="ghost"
        size="icon"
        className="absolute top-3 right-3 size-(--control-sm) rounded-full"
        aria-label={t("calendar.device.dismiss")}
        onClick={dismiss}
      >
        <X />
      </Button>
      <div className="grid gap-1 pr-8">
        <h2 className="font-medium">{t("calendar.device.offer", { device: name })}</h2>
        <p className="text-sm text-muted-foreground">
          {t("calendar.device.offerHint", { device: name })}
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
          {pending ? <Loader2 className="animate-spin" /> : <CalendarPlus />}
          {t("calendar.device.add")}
        </Button>
        <Button variant="ghost" className="h-11 rounded-full px-5" onClick={dismiss}>
          {t("calendar.device.dismiss")}
        </Button>
      </div>
    </section>
  );
}
