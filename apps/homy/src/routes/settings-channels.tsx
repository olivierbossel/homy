import {
  type ChannelKind,
  formatDate,
  type LinkCode,
  useChannelLinks,
  useChannels,
  useCreateLinkCode,
  useCurrentHousehold,
  useDeleteChannelLink,
  useMe,
  useRemoveTelegram,
  useRemoveWhatsapp,
  useSession,
  useSetTelegram,
  useSetWhatsapp,
} from "@homy/core";
import { ExternalLink, Link2, Loader2, MessageCircle, Send, Unlink } from "lucide-react";
import { type FormEvent, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { errorMessage } from "@/lib/errors";
import { CopyField, Section } from "./settings";

/** Telegram and WhatsApp: admins connect the household's bot/number, members link their chats. */
export function ChannelSettings() {
  const { t } = useTranslation();
  const status = useChannels();
  const household = useCurrentHousehold();
  const admin = household?.role !== "member";
  const tg = status.data?.telegram;
  const wa = status.data?.whatsapp;
  return (
    <div className="grid gap-4">
      <Section title="Telegram" hint={t("channels.telegramHint")}>
        {tg?.configured ? (
          <div className="grid gap-6">
            <Connected
              label={t("channels.connectedAs", { name: `@${tg.username ?? "bot"}` })}
              admin={admin}
              channel="telegram"
            />
            <LinkMine channel="telegram" bot={tg.username ?? undefined} />
          </div>
        ) : admin ? (
          <TelegramSetup />
        ) : (
          <p className="text-sm text-muted-foreground">{t("channels.askAdmin")}</p>
        )}
      </Section>
      <Section title="WhatsApp" hint={t("channels.whatsappHint")}>
        {wa?.configured ? (
          <div className="grid gap-6">
            <Connected
              label={t("channels.connectedNumber", { id: wa.phone_number_id ?? "" })}
              admin={admin}
              channel="whatsapp"
            />
            {admin && wa.verify_token && (
              <WebhookInfo path={wa.webhook_path} verify={wa.verify_token} />
            )}
            <LinkMine channel="whatsapp" />
          </div>
        ) : admin ? (
          <WhatsappSetup />
        ) : (
          <p className="text-sm text-muted-foreground">{t("channels.askAdmin")}</p>
        )}
      </Section>
    </div>
  );
}

function Connected({
  label,
  admin,
  channel,
}: {
  label: string;
  admin: boolean;
  channel: ChannelKind;
}) {
  const { t } = useTranslation();
  const removeTg = useRemoveTelegram();
  const removeWa = useRemoveWhatsapp();
  const remove = channel === "telegram" ? removeTg : removeWa;
  return (
    <div className="flex flex-wrap items-center gap-3">
      <span className="size-2 rounded-full bg-success" />
      <p className="flex-1 font-medium">{label}</p>
      {admin && (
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
      )}
    </div>
  );
}

function TelegramSetup() {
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
    <form className="grid gap-5" onSubmit={submit}>
      <ol className="grid list-decimal gap-1.5 pl-5 text-sm text-muted-foreground marker:text-foreground">
        <li>{t("channels.tgStep1")}</li>
        <li>{t("channels.tgStep2")}</li>
        <li>{t("channels.tgStep3")}</li>
      </ol>
      <div className="flex flex-wrap items-end gap-3">
        <div className="grid min-w-0 flex-1 gap-2">
          <Label htmlFor="tg-token">{t("channels.botToken")}</Label>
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
      </div>
    </form>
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

function LinkMine({ channel, bot }: { channel: ChannelKind; bot?: string }) {
  const { t, i18n } = useTranslation();
  const [code, setCode] = useState<LinkCode | null>(null);
  const create = useCreateLinkCode();
  const links = useChannelLinks(!!code);
  const remove = useDeleteChannelLink();
  const allowed = useMe().data?.policy?.channels_allowed;
  const mine = (links.data ?? []).filter((l) => l.channel === channel);
  const count = mine.length;

  // Hide the code once the chat shows up as linked.
  const [before, setBefore] = useState(0);
  useEffect(() => {
    if (code && count > before) {
      setCode(null);
      toast.success(t("channels.linkedToast"));
    }
  }, [code, count, before, t]);

  const command = channel === "telegram" ? `/start ${code?.code}` : `link ${code?.code}`;
  if (allowed === false)
    return (
      <div className="grid gap-1 border-t border-border pt-6">
        <p className="font-medium">{t("channels.yourChats")}</p>
        <p className="text-sm text-muted-foreground">{t("channels.offForYou")}</p>
      </div>
    );
  return (
    <div className="grid gap-4 border-t border-border pt-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <p className="font-medium">{t("channels.yourChats")}</p>
          <p className="text-sm text-muted-foreground">{t("channels.yourChatsHint")}</p>
        </div>
        <Button
          variant="outline"
          className="h-10 rounded-full"
          disabled={create.isPending}
          onClick={() => {
            setBefore(count);
            create.mutate(
              { channel, lang: i18n.language },
              { onSuccess: setCode, onError: (err) => toast.error(errorMessage(err, t)) },
            );
          }}
        >
          <Link2 /> {t(channel === "telegram" ? "channels.linkTelegram" : "channels.linkWhatsapp")}
        </Button>
      </div>

      {code && (
        <div className="grid gap-3 rounded-2xl bg-brand-soft p-5">
          <p className="numeral text-4xl tracking-[0.2em] tabular-nums">{code.code}</p>
          <p className="text-sm">
            {channel === "telegram"
              ? t("channels.sendTelegram", { command, bot: bot ? `@${bot}` : "" })
              : t("channels.sendWhatsapp", { command })}
          </p>
          {code.url && (
            <Button asChild className="h-10 w-fit rounded-full">
              <a href={code.url} target="_blank" rel="noreferrer">
                <ExternalLink /> {t("channels.openTelegram")}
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
      )}

      {count > 0 && (
        <ul className="divide-y divide-border">
          {mine.map((l) => (
            <li key={l.id} className="flex items-center gap-3 py-3">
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
          ))}
        </ul>
      )}
    </div>
  );
}
