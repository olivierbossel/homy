import {
  type ChannelKind,
  formatDate,
  isManager,
  type LinkCode,
  useChannelLinks,
  useChannels,
  useCreateLinkCode,
  useCurrentHousehold,
  useDeleteChannelLink,
  useMe,
  usePairWhatsapp,
  useRemoveTelegram,
  useRemoveWhatsapp,
  useSession,
  useSetTelegram,
  useSetWhatsapp,
  useWhatsappPairing,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import {
  Check,
  ExternalLink,
  Link2,
  Loader2,
  Lock,
  MessageCircle,
  QrCode,
  Send,
  TriangleAlert,
  Unlink,
} from "lucide-react";
import QRCode from "qrcode";
import { type FormEvent, type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenu } from "@/components/item-menu";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { CopyField, Section } from "./settings-ui";

/** Household settings → Channels: the owner and admins connect the household's bot and number,
 * step by step, and test them by linking their own chat. */
export function ChannelSetup() {
  const { t } = useTranslation();
  const status = useChannels();
  const tg = status.data?.telegram;
  const wa = status.data?.whatsapp;
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <Section title="Telegram" hint={t("channels.telegramHint")}>
        <TelegramWizard connected={!!tg?.configured} bot={tg?.username ?? undefined} />
      </Section>
      <Section title="WhatsApp" hint={t("channels.whatsappHint")}>
        {wa?.configured ? (
          <div className="grid gap-6">
            {wa.mode === "bridge" ? (
              <>
                <Connected
                  label={t("channels.connectedPhone", { number: wa.number ?? "" })}
                  channel="whatsapp"
                />
                <BridgeHealth />
              </>
            ) : (
              <>
                <Connected
                  label={t("channels.connectedNumber", { id: wa.phone_number_id ?? "" })}
                  channel="whatsapp"
                />
                {wa.verify_token && <WebhookInfo path={wa.webhook_path} verify={wa.verify_token} />}
              </>
            )}
            <Steps>
              <Step n={wa.mode === "bridge" ? 3 : 2} title={t("channels.wa.step3Title")} active>
                <p>{t("channels.wa.step3")}</p>
                <LinkMine channel="whatsapp" number={wa.number ?? undefined} compact />
              </Step>
            </Steps>
          </div>
        ) : wa?.bridge_available ? (
          <Tabs defaultValue="easy" className="gap-5">
            <TabsList>
              <TabsTrigger value="easy">{t("channels.wa.easy")}</TabsTrigger>
              <TabsTrigger value="advanced">{t("channels.wa.advanced")}</TabsTrigger>
            </TabsList>
            <TabsContent value="easy">
              <WhatsappBridgeWizard />
            </TabsContent>
            <TabsContent value="advanced">
              <WhatsappSetup />
            </TabsContent>
          </Tabs>
        ) : (
          <div className="grid gap-5">
            <p className="rounded-2xl bg-accent/50 p-4 text-sm">{t("channels.wa.noBridge")}</p>
            <WhatsappSetup />
          </div>
        )}
      </Section>
    </div>
  );
}

/** Settings → Messaging: I link my own Telegram and WhatsApp chats to Homy. */
export function MessagingSettings() {
  const { t } = useTranslation();
  const status = useChannels();
  const manager = isManager(useCurrentHousehold()?.role);
  const tg = status.data?.telegram;
  const wa = status.data?.whatsapp;
  const notSetUp = (
    <p className="text-sm text-muted-foreground">
      {manager ? (
        <Link
          to="/household/$section"
          params={{ section: "channels" }}
          className="text-primary underline-offset-4 hover:underline"
        >
          {t("channels.setUpLink")}
        </Link>
      ) : (
        t("channels.askAdmin")
      )}
    </p>
  );
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <div className="panel flex max-w-3xl gap-4 p-(--panel-pad)">
        <Lock className="mt-0.5 size-5 shrink-0 text-muted-foreground" aria-hidden />
        <div className="grid gap-1">
          <p className="font-medium">{t("channels.privacyTitle")}</p>
          <p className="text-sm text-muted-foreground">{t("channels.privacy")}</p>
        </div>
      </div>
      <Section title="Telegram" hint={t("channels.telegramMineHint")}>
        {tg?.configured ? <LinkMine channel="telegram" bot={tg.username ?? undefined} /> : notSetUp}
      </Section>
      <Section title="WhatsApp" hint={t("channels.whatsappMineHint")}>
        {wa?.configured ? (
          <LinkMine channel="whatsapp" number={wa.number ?? undefined} />
        ) : (
          notSetUp
        )}
      </Section>
    </div>
  );
}

// ---------------------------------------------------------------- steps

function Steps({ children }: { children: ReactNode }) {
  return <ol className="grid gap-6">{children}</ol>;
}

/** One numbered step: done steps show a check, the step to do now stands out. */
function Step({
  n,
  title,
  done,
  active,
  children,
}: {
  n: number;
  title: string;
  done?: boolean;
  active?: boolean;
  children?: ReactNode;
}) {
  const { t } = useTranslation();
  return (
    <li className="grid grid-cols-[2rem_1fr] gap-x-4">
      <span
        className={cn(
          "flex size-8 items-center justify-center rounded-full text-sm font-medium tabular-nums",
          done
            ? "bg-success/15 text-success"
            : active
              ? "bg-primary text-primary-foreground"
              : "bg-secondary text-muted-foreground",
        )}
      >
        {done ? <Check className="size-4" aria-label={t("channels.done")} /> : n}
      </span>
      <div className={cn("grid gap-3 pt-1", !active && !done && "opacity-60")}>
        <h3 className="text-base font-medium text-foreground">{title}</h3>
        {children && <div className="grid gap-3 text-sm text-muted-foreground">{children}</div>}
      </div>
    </li>
  );
}

/** "Something's wrong?": the common mistakes, hidden until asked for. */
function Help({ text }: { text: string }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return (
    <div className="grid gap-2">
      <Button
        type="button"
        variant="link"
        className="h-auto w-fit p-0 text-sm"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {open ? t("channels.hideHelp") : t("channels.help")}
      </Button>
      {open && <p className="text-sm text-muted-foreground">{text}</p>}
    </div>
  );
}

function Qr({ value, label, size = 192 }: { value: string; label: string; size?: number }) {
  const [svg, setSvg] = useState("");
  useEffect(() => {
    let live = true;
    QRCode.toString(value, { type: "svg", margin: 1, errorCorrectionLevel: "M" }).then((s) => {
      if (live) setSvg(s);
    });
    return () => {
      live = false;
    };
  }, [value]);
  return (
    <div
      role="img"
      aria-label={label}
      data-qr={value}
      className="rounded-2xl bg-white p-3 ring-1 ring-border"
      style={{ width: size, height: size }}
      // biome-ignore lint/security/noDangerouslySetInnerHtml: SVG made locally by `qrcode`
      dangerouslySetInnerHTML={{ __html: svg }}
    />
  );
}

/** Phones and tablets open the chat app directly; computers show a QR code to scan. */
function useTouchScreen() {
  const [touch] = useState(
    () => typeof window !== "undefined" && window.matchMedia("(pointer: coarse)").matches,
  );
  return touch;
}

// ---------------------------------------------------------------- Telegram

function TelegramWizard({ connected, bot }: { connected: boolean; bot?: string }) {
  const { t } = useTranslation();
  const set = useSetTelegram();
  const [token, setToken] = useState("");
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (token.trim())
      set.mutate(token.trim(), {
        onSuccess: () => setToken(""),
        onError: (err) => toast.error(errorMessage(err, t)),
      });
  };
  return (
    <div className="grid gap-6">
      {connected && (
        <Connected
          label={t("channels.connectedAs", { name: `@${bot ?? "bot"}` })}
          channel="telegram"
        />
      )}
      <Steps>
        {!connected && (
          <>
            <Step n={1} title={t("channels.tg.step1Title")} active>
              <p>{t("channels.tg.step1")}</p>
              <Button asChild variant="outline" className="h-(--control-sm) w-fit rounded-full">
                <a href="https://t.me/BotFather" target="_blank" rel="noreferrer">
                  <ExternalLink /> {t("channels.tg.openBotFather")}
                </a>
              </Button>
            </Step>
            <Step n={2} title={t("channels.tg.step2Title")} active>
              <p>{t("channels.tg.step2")}</p>
            </Step>
            <Step n={3} title={t("channels.tg.step3Title")} active>
              <p>{t("channels.tg.step3")}</p>
              <form className="flex flex-wrap items-end gap-3" onSubmit={submit}>
                <div className="grid min-w-0 flex-1 gap-2">
                  <Label htmlFor="tg-token" className="text-foreground">
                    {t("channels.botToken")}
                  </Label>
                  <Input
                    id="tg-token"
                    value={token}
                    onChange={(e) => setToken(e.target.value)}
                    placeholder="123456789:AA…"
                    autoComplete="off"
                    spellCheck={false}
                    className="h-11 rounded-xl font-mono"
                  />
                </div>
                <Button
                  type="submit"
                  className="h-11 rounded-full px-5"
                  disabled={set.isPending || !token.trim()}
                >
                  {set.isPending ? <Loader2 className="animate-spin" /> : <Send />}
                  {t("channels.connect")}
                </Button>
              </form>
              <Help text={t("channels.tg.helpText")} />
            </Step>
          </>
        )}
        <Step n={4} title={t("channels.tg.step4Title")} active={connected}>
          <p>{t("channels.tg.step4")}</p>
          {connected && <LinkMine channel="telegram" bot={bot} compact />}
        </Step>
      </Steps>
    </div>
  );
}

// ---------------------------------------------------------------- WhatsApp

function WhatsappBridgeWizard() {
  const { t } = useTranslation();
  const pair = usePairWhatsapp();
  const [started, setStarted] = useState(false);
  const pairing = useWhatsappPairing(started, started);
  const p = pairing.data ?? pair.data;
  const [byPhone, setByPhone] = useState(false);
  const [phone, setPhone] = useState("");
  const linked = p?.state === "connected";

  useEffect(() => {
    if (linked) toast.success(t("channels.wa.linkedToast"));
  }, [linked, t]);

  const start = (withPhone?: string) => {
    setStarted(true);
    pair.mutate(withPhone, { onError: (err) => toast.error(errorMessage(err, t)) });
  };
  // The QR code expired or pairing stopped: offer a new one.
  const stale = started && !pair.isPending && p && p.state !== "pairing" && !linked;

  return (
    <Steps>
      <Step n={1} title={t("channels.wa.step1Title")} active>
        <p>{t("channels.wa.step1")}</p>
        <p className="flex gap-2 rounded-2xl bg-warning/10 p-3 text-foreground">
          <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" aria-hidden />
          {t("channels.wa.warning")}
        </p>
      </Step>
      <Step n={2} title={t("channels.wa.step2Title")} active done={linked}>
        {!byPhone ? (
          <>
            <p>{t("channels.wa.step2")}</p>
            {p?.qr && !stale ? (
              <Qr value={p.qr} label={t("channels.wa.qrAlt")} size={224} />
            ) : (
              <Button
                className="h-(--control-sm) w-fit rounded-full"
                disabled={pair.isPending}
                onClick={() => start()}
              >
                {pair.isPending ? <Loader2 className="animate-spin" /> : <QrCode />}
                {stale ? t("channels.wa.newQr") : t("channels.wa.showQr")}
              </Button>
            )}
          </>
        ) : (
          <>
            <form
              className="flex flex-wrap items-end gap-3"
              onSubmit={(e) => {
                e.preventDefault();
                if (phone.trim()) start(phone.trim());
              }}
            >
              <div className="grid min-w-0 flex-1 gap-2">
                <Label htmlFor="wa-phone" className="text-foreground">
                  {t("channels.wa.phone")}
                </Label>
                <Input
                  id="wa-phone"
                  type="tel"
                  value={phone}
                  onChange={(e) => setPhone(e.target.value)}
                  placeholder="+41 79 123 45 67"
                  autoComplete="off"
                  className="h-11 rounded-xl"
                />
              </div>
              <Button
                type="submit"
                className="h-11 rounded-full px-5"
                disabled={pair.isPending || !phone.trim()}
              >
                {pair.isPending && <Loader2 className="animate-spin" />}
                {t("channels.wa.getCode")}
              </Button>
            </form>
            {p?.code && !stale && (
              <div className="grid gap-2 rounded-2xl bg-brand-soft p-5 text-foreground">
                <p className="numeral text-3xl tracking-[0.2em]">{p.code}</p>
                <p className="text-sm">{t("channels.wa.codeHint")}</p>
              </div>
            )}
          </>
        )}
        {started && p?.state === "pairing" && (
          <p className="flex items-center gap-2 text-xs">
            <Loader2 className="size-3 animate-spin motion-reduce:animate-none" />
            {t("channels.wa.waitingPhone")}
          </p>
        )}
        <Button
          type="button"
          variant="link"
          className="h-auto w-fit p-0 text-sm"
          onClick={() => setByPhone(!byPhone)}
        >
          {byPhone ? t("channels.wa.useQr") : t("channels.wa.usePhone")}
        </Button>
        <Help text={t("channels.wa.helpText")} />
      </Step>
      <Step n={3} title={t("channels.wa.step3Title")}>
        <p>{t("channels.wa.step3")}</p>
      </Step>
    </Steps>
  );
}

/** A linked spare phone that went offline or was unlinked from WhatsApp. */
function BridgeHealth() {
  const { t } = useTranslation();
  const p = useWhatsappPairing(true, false).data;
  if (!p || p.state === "connected" || p.state === "connecting") return null;
  return (
    <p className="flex gap-2 rounded-2xl bg-warning/10 p-3 text-sm">
      <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning" aria-hidden />
      {t("channels.wa.offline")}
    </p>
  );
}

function Connected({ label, channel }: { label: string; channel: ChannelKind }) {
  const { t } = useTranslation();
  const removeTg = useRemoveTelegram();
  const removeWa = useRemoveWhatsapp();
  const remove = channel === "telegram" ? removeTg : removeWa;
  return (
    <div className="flex flex-wrap items-center gap-3">
      <span className="size-2 rounded-full bg-success" />
      <p className="flex-1 font-medium">{label}</p>
      <Button
        variant="outline"
        size="sm"
        className="rounded-full text-destructive hover:text-destructive"
        disabled={remove.isPending}
        onClick={() => {
          if (window.confirm(t("channels.disconnectConfirm"))) remove.mutate(undefined);
        }}
      >
        {t("channels.disconnect")}
      </Button>
    </div>
  );
}

function WhatsappSetup() {
  const { t } = useTranslation();
  const set = useSetWhatsapp();
  const [form, setForm] = useState({ phone_number_id: "", access_token: "", app_secret: "" });
  const field = (k: keyof typeof form, label: string, mono = true) => (
    <div className="grid gap-2">
      <Label htmlFor={`wa-${k}`}>{label}</Label>
      <Input
        id={`wa-${k}`}
        value={form[k]}
        onChange={(e) => setForm({ ...form, [k]: e.target.value })}
        autoComplete="off"
        spellCheck={false}
        type={k === "phone_number_id" ? "text" : "password"}
        className={`h-11 rounded-xl ${mono ? "font-mono" : ""}`}
      />
    </div>
  );
  return (
    <form
      className="grid gap-5"
      onSubmit={(e) => {
        e.preventDefault();
        set.mutate(form, { onError: (err) => toast.error(errorMessage(err, t)) });
      }}
    >
      <p className="text-sm text-muted-foreground">{t("channels.waNeeds")}</p>
      <div className="grid gap-4 sm:grid-cols-3">
        {field("phone_number_id", t("channels.phoneNumberId"))}
        {field("access_token", t("channels.accessToken"))}
        {field("app_secret", t("channels.appSecret"))}
      </div>
      <Button
        type="submit"
        className="h-11 w-fit rounded-full px-5"
        disabled={set.isPending || Object.values(form).some((v) => !v.trim())}
      >
        {set.isPending ? <Loader2 className="animate-spin" /> : <MessageCircle />}
        {t("channels.connect")}
      </Button>
    </form>
  );
}

function WebhookInfo({ path, verify }: { path: string; verify: string }) {
  const { t } = useTranslation();
  const server = useSession((s) => s.serverUrl) || window.location.origin;
  return (
    <div className="grid gap-3 rounded-2xl bg-accent/50 p-4">
      <p className="text-sm">{t("channels.webhookHint")}</p>
      <div className="grid gap-1.5">
        <p className="text-xs font-medium text-muted-foreground">{t("channels.callbackUrl")}</p>
        <CopyField value={`${server.replace(/\/$/, "")}${path}`} />
      </div>
      <div className="grid gap-1.5">
        <p className="text-xs font-medium text-muted-foreground">{t("channels.verifyToken")}</p>
        <CopyField value={verify} />
      </div>
    </div>
  );
}

// ---------------------------------------------------------------- linking my chat

/** Link my own chat: a code, with a link that opens the chat with it typed in (a QR code on
 * computers), and a live "linked" once my message arrives. */
function LinkMine({
  channel,
  bot,
  number,
  compact,
}: {
  channel: ChannelKind;
  bot?: string;
  number?: string;
  /** Inside the admin's wizard: no heading. */
  compact?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const [code, setCode] = useState<LinkCode | null>(null);
  const create = useCreateLinkCode();
  const links = useChannelLinks(!!code);
  const remove = useDeleteChannelLink();
  const touch = useTouchScreen();
  const allowed = useMe().data?.policy?.channels_allowed;
  const mine = (links.data ?? []).filter((l) => l.channel === channel);
  const count = mine.length;

  // Hide the code once the chat shows up as linked.
  const [before, setBefore] = useState(0);
  const [justLinked, setJustLinked] = useState(false);
  useEffect(() => {
    if (code && count > before) {
      setCode(null);
      setJustLinked(true);
      toast.success(t("channels.linkedToast"));
    }
  }, [code, count, before, t]);

  const command = channel === "telegram" ? `/start ${code?.code}` : `link ${code?.code}`;
  if (allowed === false)
    return (
      <div className="grid gap-1">
        <p className="font-medium text-foreground">{t("channels.yourChats")}</p>
        <p className="text-sm text-muted-foreground">{t("channels.offForYou")}</p>
      </div>
    );
  const linkButton = (
    <Button
      variant={compact ? "default" : "outline"}
      className="h-(--control-sm) w-fit rounded-full"
      disabled={create.isPending}
      onClick={() => {
        setBefore(count);
        setJustLinked(false);
        create.mutate(
          { channel, lang: i18n.language },
          { onSuccess: setCode, onError: (err) => toast.error(errorMessage(err, t)) },
        );
      }}
    >
      <Link2 /> {t(channel === "telegram" ? "channels.linkTelegram" : "channels.linkWhatsapp")}
    </Button>
  );
  return (
    <div className="grid gap-4 text-foreground">
      {compact ? (
        linkButton
      ) : (
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <p className="font-medium">{t("channels.yourChats")}</p>
            <p className="text-sm text-muted-foreground">{t("channels.yourChatsHint")}</p>
          </div>
          {linkButton}
        </div>
      )}

      {code && (
        <div className="flex flex-wrap items-start gap-6 rounded-2xl bg-brand-soft p-5">
          <div className="grid min-w-0 flex-1 basis-64 gap-3">
            <p className="numeral text-4xl tracking-[0.2em] tabular-nums">{code.code}</p>
            <p className="text-sm">
              {channel === "telegram"
                ? t("channels.sendTelegram", { command, bot: bot ? `@${bot}` : "" })
                : number
                  ? t("channels.sendWhatsappTo", { command, number })
                  : t("channels.sendWhatsapp", { command })}
            </p>
            {code.url && (
              <Button asChild className="h-(--control-sm) w-fit rounded-full">
                <a href={code.url} target="_blank" rel="noreferrer">
                  <ExternalLink />{" "}
                  {channel === "telegram" ? t("channels.openTelegram") : t("channels.openWhatsapp")}
                </a>
              </Button>
            )}
            <p className="flex items-center gap-2 text-xs text-muted-foreground">
              <Loader2 className="size-3 animate-spin motion-reduce:animate-none" />
              {t("channels.waiting", {
                time: new Date(code.expires_at).toLocaleTimeString(i18n.language, {
                  hour: "2-digit",
                  minute: "2-digit",
                }),
              })}
            </p>
          </div>
          {code.url && !touch && (
            <div className="grid justify-items-start gap-2">
              <Qr value={code.url} label={t("channels.qrAlt")} size={148} />
              <p className="max-w-[148px] text-xs text-muted-foreground">
                {t("channels.scanHint")}
              </p>
            </div>
          )}
        </div>
      )}

      {justLinked && (
        <p className="flex items-center gap-2 text-sm">
          <Check className="size-4 text-success" aria-hidden />
          {t("channels.firstMessage")}
        </p>
      )}

      {count > 0 && (
        <ul className="divide-y divide-border">
          {mine.map((l) => (
            <ItemMenu
              key={l.id}
              actions={[
                {
                  label: t("channels.unlink"),
                  icon: Unlink,
                  destructive: true,
                  onSelect: () => remove.mutate(l.id),
                },
              ]}
            >
              <li className="flex items-center gap-3 py-3">
                <div className="min-w-0 flex-1">
                  <p className="truncate font-medium">{l.display_name || t("channels.unnamed")}</p>
                  <p className="text-sm text-muted-foreground">
                    {l.last_seen_at
                      ? t("channels.lastSeen", { date: formatDate(l.last_seen_at, i18n.language) })
                      : t("channels.linkedOn", { date: formatDate(l.created_at, i18n.language) })}
                  </p>
                </div>
                <Button
                  variant="ghost"
                  size="sm"
                  className="rounded-full text-muted-foreground"
                  onClick={() => remove.mutate(l.id)}
                >
                  <Unlink /> {t("channels.unlink")}
                </Button>
              </li>
            </ItemMenu>
          ))}
        </ul>
      )}
    </div>
  );
}
