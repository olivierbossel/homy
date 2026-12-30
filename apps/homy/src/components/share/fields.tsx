import { useShareBase } from "@homy/core";
import {
  Ban,
  Check,
  Copy,
  Lock,
  type LucideIcon,
  Mail,
  Pencil,
  QrCode,
  Share2,
  Trash2,
  X,
} from "lucide-react";
import QRCode from "qrcode";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import {
  type ItemAction,
  type ItemActions,
  ItemMenu,
  ItemMenuButton,
} from "@/components/item-menu";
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
import { cn } from "@/lib/utils";
import { linkCan } from "./link-can";
import { PickBox, type Picking, pickRow } from "./picking";
import type { AnyLink } from "./store";

// What every link has, whatever it opens: the fields of its form, its options and its row in a list.

const EXPIRY = ["never", "1", "7", "30"] as const;

/** What the form of any link asks: its name, how long it works and its password. */
export interface LinkFieldValues {
  name: string;
  /** `same`: the date the link already has. */
  expiry: (typeof EXPIRY)[number] | "same";
  password: string;
  /** The link keeps the password it has. */
  keep: boolean;
}

/** The fields of a new link, or of one to change (`ownName`: the name it was given, if any). */
export const linkFields = (link?: AnyLink | null, ownName = ""): LinkFieldValues => ({
  name: ownName,
  expiry: link?.expires_at ? "same" : "never",
  password: "",
  keep: !!link?.has_password,
});

/** What to send of the fields; what stays as it is is left out. */
export function linkSettings({ name, expiry, password, keep }: LinkFieldValues) {
  const at = () => new Date(Date.now() + Number(expiry) * 86_400_000).toISOString();
  return {
    name: name.trim() || null,
    ...(expiry !== "same" && { expires_at: expiry === "never" ? null : at() }),
    ...((password.trim() || !keep) && { password: password.trim() || null }),
  };
}

export function LinkFields({
  value,
  onChange,
  link,
  placeholder,
}: {
  value: LinkFieldValues;
  onChange: (value: LinkFieldValues) => void;
  /** The link to change. */
  link?: AnyLink | null;
  /** What visitors see without a name: that of what is shared. */
  placeholder: string;
}) {
  const { t } = useTranslation();
  const id = useId();
  const date = useDay();
  const set = (change: Partial<LinkFieldValues>) => onChange({ ...value, ...change });
  return (
    <>
      <div className="grid gap-1.5">
        <Label htmlFor={`${id}-name`}>{t("shares.name")}</Label>
        <Input
          id={`${id}-name`}
          value={value.name}
          maxLength={100}
          autoComplete="off"
          placeholder={placeholder}
          aria-describedby={`${id}-name-hint`}
          onChange={(e) => set({ name: e.target.value })}
        />
        <p id={`${id}-name-hint`} className="text-xs text-muted-foreground">
          {t("shares.nameHint")}
        </p>
      </div>
      <div className="grid gap-3 sm:grid-cols-2">
        <div className="grid content-start gap-1.5">
          <Label htmlFor={`${id}-expiry`}>{t("shares.expires")}</Label>
          <Select
            value={value.expiry}
            onValueChange={(v) => set({ expiry: v as LinkFieldValues["expiry"] })}
          >
            <SelectTrigger id={`${id}-expiry`} className="w-full">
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
          <Label htmlFor={`${id}-password`}>{t("shares.password")}</Label>
          <Input
            id={`${id}-password`}
            type="password"
            autoComplete="new-password"
            value={value.password}
            placeholder={value.keep ? t("shares.passwordKept") : t("shares.passwordNone")}
            onChange={(e) => set({ password: e.target.value })}
          />
          {link?.has_password && (
            <Button
              type="button"
              size="sm"
              variant="destructive-ghost"
              className="justify-self-start"
              aria-pressed={!value.keep}
              onClick={() => set({ keep: !value.keep })}
            >
              {t("shares.passwordRemove")}
            </Button>
          )}
        </div>
      </div>
    </>
  );
}

/** Something a link allows, on or off. */
export function LinkOption({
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
      <div className="grid min-w-0 gap-1">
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

function useDay() {
  const { i18n } = useTranslation();
  return (iso: string) =>
    new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium" }).format(new Date(iso));
}

/** Where share links open: the page's own address in a browser, else the server's. */
export function useLinkOrigin(): string {
  const base = useShareBase();
  return window.location.protocol.startsWith("http") ? window.location.origin : base;
}

/** Copy the address of a link, with a toast. */
export function useCopyAddress() {
  const { t } = useTranslation();
  return async (address: string) => {
    try {
      await navigator.clipboard.writeText(address);
      toast.success(t("shares.copied"));
    } catch {
      toast.error(t("shares.copyFailed"));
    }
  };
}

/**
 * A link in a list: its name and state, what it allows, and what can be done with it. The same
 * actions are in its "…" menu and its context menu.
 */
export function LinkRow({
  link,
  address,
  icon: Icon,
  made,
  about = [],
  onEmail,
  onEdit,
  editing,
  onStop,
  onForget,
  place,
  onDecide,
  picking,
  pickedActions,
}: {
  link: AnyLink;
  address: string;
  /** What it opens, in a list of links to all sorts of things. */
  icon?: LucideIcon;
  /** It was just made. */
  made?: boolean;
  /** What to say of it besides what every link has: first where it leads, then its own options. */
  about?: (string | false | null | undefined)[];
  /** Send it by email, when Homy can. */
  onEmail?: () => void;
  /** Change its settings; `editing` while that is under way in the same window. */
  onEdit?: () => void;
  editing?: boolean;
  onStop?: () => void;
  /** Delete it for good, once it is over. */
  onForget?: () => void;
  /** Where what it opens is, in Homy. */
  place?: ItemAction | null | false;
  /** Approve or refuse a child's link that waits. */
  onDecide?: (approve: boolean) => void;
  /** It can be picked among others. */
  picking?: Picking;
  /** What its context menu offers instead once it is picked: what to do with all of them. */
  pickedActions?: ItemActions;
}) {
  const { t } = useTranslation();
  const date = useDay();
  const copy = useCopyAddress();
  const [code, setCode] = useState(false);
  const can = linkCan(link);
  const active = can.copy;
  const change = !!onEdit && can.change;
  const forget = !!onForget && can.forget;
  // Where it can't be deleted, one that expired can still be stopped.
  const stop = !!onStop && link.status !== "revoked" && !forget;
  const decide = can.decide ? onDecide : undefined;
  const actions: ItemActions = [
    decide && { label: t("shares.approve"), icon: Check, onSelect: () => decide(true) },
    decide && {
      label: t("shares.refuse"),
      icon: X,
      destructive: true,
      onSelect: () => decide(false),
    },
    active && { label: t("shares.copy"), icon: Copy, onSelect: () => void copy(address) },
    change && { label: t("shares.change"), icon: Pencil, onSelect: onEdit },
    active &&
      link.mine &&
      !!onEmail && { label: t("shares.byEmail"), icon: Mail, onSelect: onEmail },
    active &&
      typeof navigator.share === "function" && {
        label: t("shares.sendWith"),
        icon: Share2,
        // Closing the device's own window is no failure.
        onSelect: () => void navigator.share({ title: link.name, url: address }).catch(() => {}),
      },
    active && { label: t("shares.qr"), icon: QrCode, onSelect: () => setCode(true) },
    place,
    stop && {
      label: t("shares.revoke"),
      icon: Ban,
      destructive: true,
      separated: true,
      onSelect: onStop,
    },
    forget && {
      label: t("shares.forget"),
      icon: Trash2,
      destructive: true,
      separated: true,
      onSelect: onForget,
    },
  ];
  return (
    <>
      <ItemMenu actions={(picking?.checked && pickedActions) || actions}>
        <li
          {...pickRow(
            picking,
            "flex flex-wrap items-center gap-2 rounded-xl bg-secondary/60 px-4 py-3 text-sm",
          )}
        >
          <PickBox picking={picking} name={link.name} />
          {Icon && <Icon className="mr-1 size-5 shrink-0 text-muted-foreground" aria-hidden />}
          <span className="grid min-w-0 flex-1 basis-48 gap-0.5">
            <span className="flex min-w-0 items-center gap-2">
              <span className="truncate font-medium">{link.name}</span>
              <Badge variant={active ? "secondary" : "outline"}>
                {t(`shares.status_${link.status}` as "shares.status_active")}
              </Badge>
              {link.has_password && (
                <Lock
                  className="size-3.5 shrink-0 text-muted-foreground"
                  aria-label={t("shares.withPassword")}
                />
              )}
              {made && (
                <Check className="size-3.5 shrink-0 text-primary" aria-label={t("shares.new")} />
              )}
            </span>
            <span className="text-xs text-muted-foreground">
              {[
                about[0],
                !link.mine && t("shares.by", { name: link.created_by_name }),
                link.expires_at
                  ? t("shares.until", { date: date(link.expires_at) })
                  : t("shares.noExpiry"),
                t("shares.views", { count: link.views }),
                !link.allow_download && t("shares.viewOnly"),
                link.allow_edit && t("shares.canEdit"),
                ...about.slice(1),
              ]
                .filter(Boolean)
                .join(" · ")}
            </span>
          </span>
          {/* On a phone, "…" is beside the name and has Stop, so that the others fit under it. */}
          {decide && (
            <>
              <Button size="sm" className="max-sm:order-1" onClick={() => decide(true)}>
                <Check />
                {t("shares.approve")}
              </Button>
              <Button
                size="sm"
                variant="destructive"
                className="max-sm:order-1"
                onClick={() => decide(false)}
              >
                <X />
                {t("shares.refuse")}
              </Button>
            </>
          )}
          {active && (
            <Button
              size="sm"
              variant="outline"
              className="max-sm:order-1"
              onClick={() => void copy(address)}
            >
              <Copy />
              {t("shares.copy")}
            </Button>
          )}
          {change && (
            <Button
              size="sm"
              variant="ghost"
              className="max-sm:order-1"
              aria-pressed={editing}
              onClick={onEdit}
            >
              <Pencil />
              {t("shares.change")}
            </Button>
          )}
          {stop && (
            <Button
              size="sm"
              variant="destructive-ghost"
              className="max-sm:hidden"
              onClick={onStop}
            >
              <Ban />
              {t("shares.revoke")}
            </Button>
          )}
          {forget && (
            <Button
              size="sm"
              variant="destructive-ghost"
              className="max-sm:order-1"
              onClick={onForget}
            >
              <Trash2 />
              {t("shares.forget")}
            </Button>
          )}
          <ItemMenuButton
            label={t("shares.more", { name: link.name })}
            className="size-(--control-sm)"
            actions={actions}
          />
        </li>
      </ItemMenu>
      {code && <CodeDialog name={link.name} address={address} onClose={() => setCode(false)} />}
    </>
  );
}

/** A link as a code that a phone's camera opens. */
function CodeDialog({
  name,
  address,
  onClose,
}: {
  name: string;
  address: string;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle className="truncate pr-8 leading-tight">{name}</DialogTitle>
          <DialogDescription>{t("shares.qrHint")}</DialogDescription>
        </DialogHeader>
        <Code text={address} label={t("shares.qrOf", { name })} className="justify-self-center" />
      </DialogContent>
    </Dialog>
  );
}

/** A QR code, made in the app. `onTooBig` when the text doesn't fit in one. */
export function Code({
  text,
  label,
  className,
  onTooBig,
}: {
  text: string;
  label: string;
  className?: string;
  onTooBig?: () => void;
}) {
  const [svg, setSvg] = useState("");
  // biome-ignore lint/correctness/useExhaustiveDependencies: once for each text
  useEffect(() => {
    let live = true;
    QRCode.toString(text, { type: "svg", margin: 1, errorCorrectionLevel: "L" })
      .then((s) => live && setSvg(s))
      .catch(() => live && onTooBig?.());
    return () => {
      live = false;
    };
  }, [text]);
  return (
    <div
      role="img"
      aria-label={label}
      className={cn("size-64 rounded-2xl bg-white p-3 [&_svg]:size-full", className)}
      // biome-ignore lint/security/noDangerouslySetInnerHtml: SVG made locally by `qrcode`
      dangerouslySetInnerHTML={{ __html: svg }}
    />
  );
}
