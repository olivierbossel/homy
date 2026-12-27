import {
  type PendingMail,
  useCancelPendingMail,
  usePendingMail,
  useSendPendingMail,
} from "@homy/core";
import { Mail, Send, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { Button } from "@/components/ui/button";

/**
 * Messages the assistant prepared to send. Nothing leaves until the member sends it here (or
 * answers yes in their chat).
 */
export function PendingMailList() {
  const pending = usePendingMail();
  const list = pending.data ?? [];
  if (list.length === 0) return null;
  return (
    <div className="grid gap-3 px-5 pb-4">
      {list.map((m) => (
        <PendingMailCard key={m.id} m={m} />
      ))}
    </div>
  );
}

function PendingMailCard({ m }: { m: PendingMail }) {
  const { t, i18n } = useTranslation();
  const send = useSendPendingMail();
  const cancel = useCancelPendingMail();
  const busy = send.isPending || cancel.isPending;
  const subject = m.subject || t("assistant.mail.noSubject");
  const doSend = () =>
    send.mutate(m.id, {
      onSuccess: () => toast.success(t("assistant.mail.sent")),
      onError: (e) => toast.error(t("assistant.mail.failed"), { description: e.message }),
    });
  const doCancel = () =>
    cancel.mutate(m.id, {
      onSuccess: () => toast(t("assistant.mail.cancelled")),
    });
  const actions = [
    { label: t("assistant.mail.send"), icon: Send, onSelect: doSend, disabled: busy },
    {
      label: t("assistant.mail.cancel"),
      icon: X,
      onSelect: doCancel,
      disabled: busy,
      destructive: true,
      separated: true,
    },
  ];
  const expires = new Date(m.expires_at).toLocaleTimeString(i18n.language, {
    hour: "2-digit",
    minute: "2-digit",
  });
  return (
    <ItemMenu actions={actions}>
      <section
        data-testid="pending-mail"
        aria-label={`${t("assistant.mail.title")}: ${subject}`}
        className="panel grid gap-3 p-(--panel-pad) text-sm"
      >
        <header className="flex items-start gap-3">
          <span className="grid size-8 shrink-0 place-items-center rounded-full bg-brand-soft text-brand">
            <Mail className="size-4" />
          </span>
          <div className="grid min-w-0 flex-1 gap-0.5">
            <p className="font-medium">{t("assistant.mail.title")}</p>
            <p className="text-xs text-muted-foreground">{t("assistant.mail.hint")}</p>
          </div>
          <ItemMenuButton actions={actions} label={t("assistant.mail.actions")} />
        </header>
        <div className="grid gap-1 text-muted-foreground">
          <p>{t("assistant.mail.from", { account: m.account })}</p>
          <p className="break-words">{t("assistant.mail.to", { to: m.to.join(", ") })}</p>
          {m.cc.length > 0 && (
            <p className="break-words">{t("assistant.mail.cc", { cc: m.cc.join(", ") })}</p>
          )}
        </div>
        <div className="grid gap-1.5 rounded-xl bg-accent/50 p-3">
          <p className="font-medium">{subject}</p>
          <p className="max-h-48 overflow-y-auto whitespace-pre-wrap">{m.body}</p>
        </div>
        <footer className="flex flex-wrap items-center gap-2">
          <span className="mr-auto text-xs text-muted-foreground">
            {t("assistant.mail.expires", { time: expires })}
          </span>
          <Button
            variant="ghost"
            size="sm"
            className="rounded-full"
            disabled={busy}
            onClick={doCancel}
          >
            {t("assistant.mail.cancel")}
          </Button>
          <Button size="sm" className="rounded-full" disabled={busy} onClick={doSend}>
            <Send />
            {t("assistant.mail.send")}
          </Button>
        </footer>
      </section>
    </ItemMenu>
  );
}
