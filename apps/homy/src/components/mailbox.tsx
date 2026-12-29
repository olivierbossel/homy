import {
  filterWords,
  formatDate,
  formatMoney,
  type Mailbox,
  type MailMonitor,
  useMailboxes,
  useMailboxFolders,
  useMailboxMessages,
  useUpdateMailbox,
} from "@homy/core";
import { ChevronDown, Loader2, Pause, Play, SlidersHorizontal } from "lucide-react";
import { type FormEvent, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { FolderField } from "@/components/folder-picker";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label, Legend } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";

/** What a new address picks up unless the member chooses. */
const STARTS_WITH = ["invitations", "bills"];
const LOOKBACK = [0, 7, 30, 90] as const;

/**
 * The monitors of an address being connected: bills and invitations when offered, set once the member's kinds
 * have loaded, unless the member already chose.
 */
export function useNewMonitors(kinds: string[]) {
  const [monitors, setMonitors] = useState<MailMonitor[]>([]);
  const chose = useRef(false);
  const offered = STARTS_WITH.filter((k) => kinds.includes(k)).join();
  useEffect(() => {
    if (!chose.current && offered)
      setMonitors(offered.split(",").map((kind) => ({ kind, from: "", subject: "" })));
  }, [offered]);
  const choose = (v: MailMonitor[]) => {
    chose.current = true;
    setMonitors(v);
  };
  return [monitors, choose] as const;
}

/**
 * The mail of a connected account: whether Homy reads it, what it picks up, and the messages it
 * picked up. Shown in the account's row in Settings → Connected accounts.
 */
export function MailboxPanel({
  mailboxId,
  editing,
  onEditing,
  live = false,
}: {
  mailboxId: string;
  /** "What to pick up" is open (the row's menu opens it too). */
  editing: boolean;
  onEditing: (open: boolean) => void;
  /** Refresh while a check runs. */
  live?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const list = useMailboxes(live);
  const m = list.data?.mailboxes.find((x) => x.id === mailboxId);
  const kinds = list.data?.kinds ?? [];
  const update = useUpdateMailbox();
  const [showMessages, setShowMessages] = useState(false);
  if (!m) return null;
  const when = m.last_checked_at
    ? t("mailboxes.lastCheck", {
        date: formatDate(m.last_checked_at, i18n.language, {
          day: "numeric",
          month: "short",
          hour: "2-digit",
          minute: "2-digit",
        }),
      })
    : t("mailboxes.neverChecked");
  return (
    <section
      className="grid gap-3 border-t pt-3"
      aria-label={t("mailboxes.mailOf", { address: m.address })}
      data-testid="mailbox"
    >
      <div className="flex flex-wrap items-center gap-2">
        <p className="min-w-0 flex-1 text-sm text-muted-foreground">
          <span className="font-medium text-foreground">{m.address}</span>
          {" · "}
          {m.paused ? t("mailboxes.paused") : when}
        </p>
        <Button
          size="sm"
          variant="ghost"
          className="rounded-full"
          disabled={update.isPending}
          onClick={() =>
            update.mutate(
              { id: m.id, body: { paused: !m.paused } },
              { onError: (e) => toast.error(errorMessage(e, t)) },
            )
          }
        >
          {m.paused ? <Play /> : <Pause />}
          {m.paused ? t("mailboxes.resume") : t("mailboxes.pause")}
        </Button>
      </div>
      {m.last_error && <p className="text-sm text-destructive">{m.last_error}</p>}
      <div className="flex flex-wrap items-center gap-2">
        {m.monitors.length === 0 && (
          <span className="text-sm text-muted-foreground">{t("mailboxes.nothingPicked")}</span>
        )}
        {m.monitors.map((mon) => (
          <Badge key={mon.kind} variant="outline" className="font-normal">
            {filterWords(mon.from ?? "").length
              ? t("mailboxes.filters", {
                  kind: t(`mailboxes.kind_${mon.kind}`),
                  from: filterWords(mon.from ?? "").join(", "),
                })
              : t("mailboxes.anySender", { kind: t(`mailboxes.kind_${mon.kind}`) })}
          </Badge>
        ))}
      </div>
      <div className="flex flex-wrap gap-2">
        {kinds.length > 0 && (
          <Button
            size="sm"
            variant="outline"
            className="rounded-full"
            onClick={() => onEditing(true)}
          >
            <SlidersHorizontal />
            {t("mailboxes.edit")}
          </Button>
        )}
        <Button
          size="sm"
          variant="ghost"
          className="rounded-full"
          aria-expanded={showMessages}
          onClick={() => setShowMessages((s) => !s)}
        >
          <ChevronDown className={cn("transition-transform", showMessages && "rotate-180")} />
          {t("mailboxes.messages")}
        </Button>
      </div>
      {showMessages && <Messages id={m.id} checkedAt={m.last_checked_at ?? null} />}
      <EditMailbox mailbox={m} kinds={kinds} open={editing} onOpenChange={onEditing} />
    </section>
  );
}

function Messages({ id, checkedAt }: { id: string; checkedAt: string | null }) {
  const { t, i18n } = useTranslation();
  const msgs = useMailboxMessages(id, checkedAt);
  if (!msgs.data) return <Loader2 className="animate-spin text-muted-foreground" />;
  if (msgs.data.length === 0)
    return <p className="text-sm text-muted-foreground">{t("mailboxes.noMessages")}</p>;
  return (
    <ul className="grid gap-2">
      {msgs.data.map((msg) => (
        <li key={msg.id} className="grid gap-0.5 text-sm" data-testid="mailbox-message">
          <div className="flex gap-2">
            <span className="min-w-0 flex-1 truncate font-medium">{msg.subject || "—"}</span>
            <span className="shrink-0 text-muted-foreground">
              {formatDate(msg.sent_at ?? msg.created_at, i18n.language, {
                day: "numeric",
                month: "short",
              })}
            </span>
          </div>
          <span className="truncate text-muted-foreground">{msg.sender}</span>
          <span className={msg.status === "failed" ? "text-destructive" : "text-muted-foreground"}>
            {msg.status === "handled" && msg.kind === "invitations"
              ? t("mailboxes.kind_invitations")
              : msg.status === "handled" && msg.statements.length === 0
                ? t("mailboxes.status_handled", { count: msg.items.length })
                : msg.status !== "handled"
                  ? t(`mailboxes.status_${msg.status}`)
                  : null}
            {msg.error ? ` · ${msg.error}` : ""}
          </span>
          {msg.statements.map((s) => (
            <span key={`${s.account_id}-${s.balance_as_of}`} data-testid="mailbox-statement">
              {s.balance_minor != null && s.balance_as_of
                ? t("mailboxes.statement", {
                    account: s.account_name,
                    balance: formatMoney(s.balance_minor, s.currency, i18n.language),
                    date: formatDate(s.balance_as_of, i18n.language, {
                      day: "numeric",
                      month: "short",
                    }),
                  })
                : t("mailboxes.statementNoBalance", { account: s.account_name })}
              <span className="text-muted-foreground">
                {" · "}
                {t("mailboxes.statementMovements", { count: s.imported })}
                {s.account_created ? ` · ${t("mailboxes.statementNew")}` : ""}
              </span>
            </span>
          ))}
        </li>
      ))}
    </ul>
  );
}

/** What an address picks up, and the folder it reads. */
function EditMailbox({
  mailbox: m,
  kinds,
  open,
  onOpenChange,
}: {
  mailbox: Mailbox;
  kinds: string[];
  open: boolean;
  onOpenChange: (o: boolean) => void;
}) {
  const { t } = useTranslation();
  const update = useUpdateMailbox();
  const [monitors, setMonitors] = useState<MailMonitor[]>(m.monitors);
  const [folder, setFolder] = useState(m.folder);
  const folders = useMailboxFolders(m.id);
  useEffect(() => {
    if (open) {
      setMonitors(m.monitors.filter((x) => kinds.includes(x.kind)));
      setFolder(m.folder);
    }
  }, [open, m, kinds]);
  const save = (e: FormEvent) => {
    e.preventDefault();
    update.mutate(
      { id: m.id, body: { monitors, folder } },
      {
        onSuccess: () => {
          toast.success(t("mailboxes.saved"));
          onOpenChange(false);
        },
        onError: (err) => toast.error(errorMessage(err, t)),
      },
    );
  };
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent size="xl">
        <DialogHeader>
          <DialogTitle className="truncate">
            {t("mailboxes.editTitle", { address: m.address })}
          </DialogTitle>
        </DialogHeader>
        <DialogBody>
          <form id={`edit-${m.id}`} className="grid gap-5" onSubmit={save}>
            <MonitorsEditor kinds={kinds} value={monitors} onChange={setMonitors} />
            <div className="grid gap-1.5">
              <Label htmlFor={`folder-${m.id}`}>{t("mailboxes.folder")}</Label>
              <FolderField
                id={`folder-${m.id}`}
                value={folder}
                onChange={setFolder}
                source={folders}
                topName={m.address}
                inputClassName="h-11 rounded-xl"
              />
            </div>
          </form>
        </DialogBody>
        <DialogFooter>
          <Button
            type="submit"
            form={`edit-${m.id}`}
            className="h-11 rounded-full px-5"
            disabled={update.isPending}
          >
            {update.isPending && <Loader2 className="animate-spin" />}
            {t("mailboxes.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Pick the kinds to monitor, each with sender and subject words. */
export function MonitorsEditor({
  kinds,
  value,
  onChange,
}: {
  kinds: string[];
  value: MailMonitor[];
  onChange: (v: MailMonitor[]) => void;
}) {
  const { t } = useTranslation();
  if (kinds.length === 0)
    return <p className="text-sm text-muted-foreground">{t("mailboxes.noKinds")}</p>;
  const set = (kind: string, patch: Partial<MailMonitor> | null) => {
    const rest = value.filter((m) => m.kind !== kind);
    if (patch === null) return onChange(rest);
    const cur = value.find((m) => m.kind === kind) ?? { kind, from: "", subject: "" };
    onChange(
      [...rest, { ...cur, ...patch }].sort((a, b) => kinds.indexOf(a.kind) - kinds.indexOf(b.kind)),
    );
  };
  return (
    <fieldset className="grid gap-3">
      <Legend>{t("mailboxes.monitors")}</Legend>
      <p className="text-sm text-muted-foreground">{t("mailboxes.monitorsHint")}</p>
      {kinds.map((kind) => {
        const m = value.find((x) => x.kind === kind);
        return (
          <fieldset
            key={kind}
            aria-labelledby={`kind-${kind}-name`}
            className="grid min-w-0 gap-3 rounded-xl border p-3"
          >
            <div className="flex items-start gap-3">
              <Checkbox
                id={`kind-${kind}`}
                checked={!!m}
                onCheckedChange={(c) => set(kind, c ? {} : null)}
              />
              <Label variant="choice" htmlFor={`kind-${kind}`} className="grid gap-0.5">
                <span id={`kind-${kind}-name`}>{t(`mailboxes.kind_${kind}`)}</span>
                <span className="font-normal text-muted-foreground">
                  {t(`mailboxes.kind_${kind}_hint`)}
                </span>
              </Label>
            </div>
            {m && (
              <div className="grid gap-3 sm:grid-cols-2">
                <div className="grid gap-1.5">
                  <Label htmlFor={`from-${kind}`}>{t("mailboxes.from")}</Label>
                  <Input
                    id={`from-${kind}`}
                    value={m.from ?? ""}
                    placeholder={t("mailboxes.fromPlaceholder")}
                    onChange={(e) => set(kind, { from: e.target.value })}
                    className="h-(--control-sm) rounded-xl"
                  />
                </div>
                <div className="grid gap-1.5">
                  <Label htmlFor={`subject-${kind}`}>{t("mailboxes.subject")}</Label>
                  <Input
                    id={`subject-${kind}`}
                    value={m.subject ?? ""}
                    placeholder={t("mailboxes.subjectPlaceholder")}
                    onChange={(e) => set(kind, { subject: e.target.value })}
                    className="h-(--control-sm) rounded-xl"
                  />
                </div>
              </div>
            )}
          </fieldset>
        );
      })}
    </fieldset>
  );
}

export function LookbackSelect({
  value,
  onChange,
}: {
  value: number;
  onChange: (v: number) => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="grid gap-1.5">
      <Label htmlFor="mail-lookback">{t("mailboxes.lookback")}</Label>
      <Select value={String(value)} onValueChange={(v) => onChange(Number(v))}>
        <SelectTrigger id="mail-lookback" className="h-11 w-full rounded-xl sm:w-64">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {LOOKBACK.map((d) => (
            <SelectItem key={d} value={String(d)}>
              {t(`mailboxes.lookback_${d}`)}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}
