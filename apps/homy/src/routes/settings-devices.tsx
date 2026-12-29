import {
  type Device,
  deviceState,
  formatBytes,
  formatDate,
  useDeleteDevice,
  useDevices,
  usePhoneAdapter,
} from "@homy/core";
import { Loader2, Smartphone, Tablet, Trash2 } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenu } from "@/components/item-menu";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { errorMessage } from "@/lib/errors";
import { ThisPhone } from "./settings-phone";
import { Section } from "./settings-ui";

/** The member's phones that back up photos, with how each one stands. */
export function DeviceSettings() {
  const phone = usePhoneAdapter();
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      {phone && <ThisPhone />}
      <DeviceList />
    </div>
  );
}

function DeviceList() {
  const { t } = useTranslation();
  const devices = useDevices();
  const [forget, setForget] = useState<Device | null>(null);
  return (
    <Section title={t("settings.devices")} hint={t("settings.devicesHint")}>
      {devices.isLoading ? (
        <Loader2 className="size-5 animate-spin text-muted-foreground" />
      ) : !devices.data?.length ? (
        <p className="text-sm text-muted-foreground">{t("settings.noDevices")}</p>
      ) : (
        <ul className="grid gap-2" aria-label={t("settings.devices")}>
          {devices.data.map((d) => (
            <ItemMenu
              key={d.id}
              actions={[
                {
                  label: t("settings.forgetDevice"),
                  icon: Trash2,
                  destructive: true,
                  onSelect: () => setForget(d),
                },
              ]}
            >
              <DeviceRow device={d} onForget={() => setForget(d)} />
            </ItemMenu>
          ))}
        </ul>
      )}
      <ForgetDialog device={forget} onClose={() => setForget(null)} />
    </Section>
  );
}

function DeviceRow({
  device: d,
  onForget,
  ...li
}: { device: Device; onForget: () => void } & React.ComponentProps<"li">) {
  const { t, i18n } = useTranslation();
  const state = deviceState(d);
  const Icon = d.platform === "ios" && /ipad/i.test(d.name) ? Tablet : Smartphone;
  return (
    <li {...li} className="flex items-center gap-3 rounded-xl px-3 py-3 ring-1 ring-border">
      <Icon className="size-5 shrink-0 text-muted-foreground" aria-hidden />
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <span className="truncate font-medium">{d.name}</span>
          <Badge variant={state === "failed" ? "destructive" : "secondary"}>
            {t(`settings.deviceState_${state}`, {
              count: state === "failed" ? d.failed : d.pending,
            })}
          </Badge>
        </div>
        <p className="mt-0.5 text-sm text-muted-foreground">
          {[
            t(`settings.devicePlatform_${d.platform}`, { defaultValue: d.platform }),
            d.last_sync
              ? t("settings.deviceLastSync", {
                  date: formatDate(d.last_sync, i18n.language, {
                    day: "numeric",
                    month: "short",
                    hour: "2-digit",
                    minute: "2-digit",
                  }),
                })
              : t("settings.deviceNeverSynced"),
            d.backed_up > 0 &&
              t("settings.deviceBackedUp", {
                count: d.backed_up,
                size: formatBytes(d.backed_up_bytes, i18n.language),
              }),
          ]
            .filter(Boolean)
            .join(" · ")}
        </p>
      </div>
      <Button variant="destructive-ghost" size="sm" onClick={onForget}>
        {t("settings.forgetDevice")}
      </Button>
    </li>
  );
}

function ForgetDialog({ device, onClose }: { device: Device | null; onClose: () => void }) {
  const { t } = useTranslation();
  const del = useDeleteDevice();
  return (
    <Dialog open={!!device} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("settings.forgetDeviceTitle", { name: device?.name })}</DialogTitle>
          <DialogDescription>{t("settings.forgetDeviceBody")}</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="ghost" onClick={onClose}>
            {t("households.cancel")}
          </Button>
          <Button
            variant="destructive"
            disabled={del.isPending}
            onClick={() =>
              device &&
              del.mutate(device.id, {
                onSuccess: () => {
                  toast.success(t("settings.deviceForgotten"));
                  onClose();
                },
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            {t("settings.forgetDevice")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
