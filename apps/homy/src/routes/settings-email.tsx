import {
  filterWords,
  formatDate,
  formatMoney,
  type Mailbox,
  type MailMonitor,
  type MailProvider,
  mailPreset,
  useCheckMailbox,
  useCreateMailbox,
  useDeleteMailbox,
  useMailboxes,
  useMailboxMessages,
  useStartMailSignIn,
  useUpdateMailbox,
} from "@homy/core";
import { ChevronDown, Loader2, Mail, Pause, Play, Plus, RefreshCw, Trash2 } from "lucide-react";
import { type FormEvent, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ConnectedAccountsHint } from "@/components/connected-accounts-hint";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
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
import { errorMessage } from "@/lib/errors";
import { Section } from "./settings-ui";

const LOOKBACK = [0, 7, 30, 90] as const;

/** Settings → Email: the member's own addresses that Homy reads. */
export function EmailSettings() {
  const { t } = useTranslation();
  const [adding, setAdding] = useState(false);
  const [waiting, setWaiting] = useState(false);
  // After "Check now", refresh for a while so the result shows when the check is done.
  const [checkingUntil, setCheckingUntil] = useState(0);
  const [, tick] = useState(0);
  const checking = checkingUntil > Date.now();
  useEffect(() => {
    if (!checking) return;
    const id = setTimeout(() => tick((n) => n + 1), checkingUntil - Date.now());
    return () => clearTimeout(id);
  }, [checking, checkingUntil]);
  const list = useMailboxes(waiting || checking);
  const data = list.data;
  // A Google or Microsoft sign-in ends in another window: stop waiting once a new address shows.
  const count = useRef<number | null>(null);
  useEffect(() => {
    const n = data?.mailboxes.length ?? 0;
    if (waiting && count.current !== null && n > count.current) {
      setWaiting(false);
      setAdding(false);
      toast.success(t("mailboxes.connected", { address: data?.mailboxes.at(-1)?.address ?? "" }));
    }
    if (!waiting) count.current = n;
  }, [data, waiting, t]);
  return (
    <Section title={t("mailboxes.title")} hint={t("mailboxes.hint")}>
      <div className="grid gap-4">
        {data && data.mailboxes.length === 0 && (
          <p className="text-sm text-muted-foreground">
            {data.kinds.length ? t("mailboxes.empty") : t("mailboxes.noKinds")}
          </p>
        )}
        {data?.mailboxes.map((m) => (
          <MailboxRow
            key={m.id}
            mailbox={m}
            kinds={data.kinds}
            onChecked={() => setCheckingUntil(Date.now() + 30_000)}
          />
        ))}
        {!!data?.kinds.length && (
          <Button
            variant="outline"
            className="h-11 w-fit rounded-full px-5"
            onClick={() => setAdding(true)}
          >
            <Plus />
            {t("mailboxes.add")}
          </Button>
        )}
        {!!data?.kinds.length && <ConnectedAccountsHint />}
      </div>
      {data && (
        <AddMailbox
          open={adding}
          onOpenChange={(o) => {
            setAdding(o);
            if (!o) setWaiting(false);
          }}
          kinds={data.kinds}
          signIn={data.sign_in as MailProvider[]}
          waiting={waiting}
          onWaiting={() => setWaiting(true)}
        />
      )}
    </Section>
  );
}

function MailboxRow({
  mailbox: m,
  kinds,
  onChecked,
}: {
  mailbox: Mailbox;
  kinds: string[];
  onChecked: () => void;
}) {
  const { t, i18n } = useTranslation();
  const [editing, setEditing] = useState(false);
  const [showMessages, setShowMessages] = useState(false);
  const update = useUpdateMailbox();
  const check = useCheckMailbox();
  const remove = useDeleteMailbox();
  const state = m.paused ? "paused" : m.last_error ? "error" : "ok";
  return (
    <div className="grid gap-3 rounded-2xl border p-4" data-testid="mailbox">
      <div className="flex flex-wrap items-center gap-3">
        <span
          className={`size-2 rounded-full ${
            state === "ok"
              ? "bg-success"
              : state === "error"
                ? "bg-destructive"
                : "bg-muted-foreground"
          }`}
        />
        <div className="grid min-w-0 flex-1">
          <p className="truncate font-medium">{m.address}</p>
          <p className="text-sm text-muted-foreground">
            {m.paused
              ? t("mailboxes.paused")
              : m.last_checked_at
                ? t("mailboxes.lastCheck", {
                    date: formatDate(m.last_checked_at, i18n.language, {
                      day: "numeric",
                      month: "short",
                      hour: "2-digit",
                      minute: "2-digit",
                    }),
                  })
                : t("mailboxes.neverChecked")}
          </p>
        </div>
        <Badge variant="secondary">{t(`mailboxes.provider_${m.provider}`)}</Badge>
      </div>
      {m.last_error && <p className="text-sm text-destructive">{m.last_error}</p>}
      <div className="flex flex-wrap gap-2">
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
        {!m.paused && (
          <Button
            size="sm"
            variant="outline"
            className="rounded-full"
            disabled={check.isPending}
            onClick={() =>
              check.mutate(m.id, {
                onSuccess: () => {
                  toast.success(t("mailboxes.checking"));
                  onChecked();
                },
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            <RefreshCw />
            {t("mailboxes.checkNow")}
          </Button>
        )}
        <Button
          size="sm"
          variant="outline"
          className="rounded-full"
          disabled={update.isPending}
          onClick={() => update.mutate({ id: m.id, body: { paused: !m.paused } })}
        >
          {m.paused ? <Play /> : <Pause />}
          {m.paused ? t("mailboxes.resume") : t("mailboxes.pause")}
        </Button>
        <Button
          size="sm"
          variant="outline"
          className="rounded-full"
          onClick={() => setEditing(true)}
        >
          {t("mailboxes.edit")}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          className="rounded-full"
          aria-expanded={showMessages}
          onClick={() => setShowMessages((s) => !s)}
        >
          <ChevronDown className={showMessages ? "rotate-180" : ""} />
          {t("mailboxes.messages")}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          className="ml-auto rounded-full text-destructive hover:text-destructive"
          disabled={remove.isPending}
          onClick={() => {
            if (window.confirm(t("mailboxes.removeConfirm", { address: m.address })))
              remove.mutate(m.id, { onError: (e) => toast.error(errorMessage(e, t)) });
          }}
        >
          <Trash2 />
          {t("mailboxes.remove")}
        </Button>
      </div>
      {showMessages && <Messages id={m.id} checkedAt={m.last_checked_at ?? null} />}
      <EditMailbox mailbox={m} kinds={kinds} open={editing} onOpenChange={setEditing} />
    </div>
  );
}

function Messages({ id, checkedAt }: { id: string; checkedAt: string | null }) {
  const { t, i18n } = useTranslation();
  const msgs = useMailboxMessages(id, checkedAt);
  if (!msgs.data) return <Loader2 className="animate-spin text-muted-foreground" />;
  if (msgs.data.length === 0)
    return <p className="text-sm text-muted-foreground">{t("mailboxes.noMessages")}</p>;
  return (
    <ul className="grid gap-2 border-t pt-3">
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
            {msg.status === "handled" && msg.statements.length === 0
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
      <legend className="mb-1 text-sm font-medium">{t("mailboxes.monitors")}</legend>
      <p className="text-sm text-muted-foreground">{t("mailboxes.monitorsHint")}</p>
      {kinds.map((kind) => {
        const m = value.find((x) => x.kind === kind);
        return (
          <div key={kind} className="grid gap-3 rounded-xl border p-3">
            <div className="flex items-start gap-3">
              <Checkbox
                id={`kind-${kind}`}
                checked={!!m}
                onCheckedChange={(c) => set(kind, c ? {} : null)}
              />
              <Label htmlFor={`kind-${kind}`} className="grid gap-0.5">
                <span>{t(`mailboxes.kind_${kind}`)}</span>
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
                    className="h-10 rounded-xl"
                  />
                </div>
                <div className="grid gap-1.5">
                  <Label htmlFor={`subject-${kind}`}>{t("mailboxes.subject")}</Label>
                  <Input
                    id={`subject-${kind}`}
                    value={m.subject ?? ""}
                    placeholder={t("mailboxes.subjectPlaceholder")}
                    onChange={(e) => set(kind, { subject: e.target.value })}
                    className="h-10 rounded-xl"
                  />
                </div>
              </div>
            )}
          </div>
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

function AddMailbox({
  open,
  onOpenChange,
  kinds,
  signIn,
  waiting,
  onWaiting,
}: {
  open: boolean;
  onOpenChange: (o: boolean) => void;
  kinds: string[];
  signIn: MailProvider[];
  waiting: boolean;
  onWaiting: () => void;
}) {
  const { t } = useTranslation();
  const create = useCreateMailbox();
  const start = useStartMailSignIn();
  const blank = {
    address: "",
    password: "",
    host: "",
    port: "993",
    username: "",
    folder: "INBOX",
  };
  const [form, setForm] = useState(blank);
  const [monitors, setMonitors] = useState<MailMonitor[]>([]);
  const [lookback, setLookback] = useState(0);
  const [advanced, setAdvanced] = useState(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: reset only when the dialog opens
  useEffect(() => {
    if (open) {
      setForm(blank);
      // Bills by default: bank statements are worth a sender filter, so they are picked on purpose.
      const first = kinds.includes("bills") ? "bills" : kinds[0];
      setMonitors(first ? [{ kind: first, from: "", subject: "" }] : []);
      setLookback(0);
      setAdvanced(false);
    }
  }, [open]);
  const preset = mailPreset(form.address);
  const host = form.host || preset?.host || "";
  const port = form.host ? Number(form.port) : (preset?.port ?? Number(form.port));

  const submit = (e: FormEvent) => {
    e.preventDefault();
    create.mutate(
      {
        address: form.address.trim(),
        password: form.password,
        host,
        port,
        username: form.username.trim() || null,
        folder: form.folder.trim() || null,
        monitors,
        lookback_days: lookback,
      },
      {
        onSuccess: (m) => {
          toast.success(t("mailboxes.connected", { address: m.address }));
          onOpenChange(false);
        },
        onError: (err) => toast.error(errorMessage(err, t)),
      },
    );
  };

  const signInWith = (provider: MailProvider) => {
    // Open the window now: a window opened after a request is often blocked.
    const w = window.open("about:blank", "_blank");
    start.mutate(
      { provider, body: { monitors, lookback_days: lookback } },
      {
        onSuccess: ({ url }) => {
          if (w) w.location.href = url;
          else window.location.href = url;
          onWaiting();
        },
        onError: (err) => {
          w?.close();
          toast.error(errorMessage(err, t));
        },
      },
    );
  };

  const field = (
    k: keyof typeof form,
    label: string,
    opts: { type?: string; placeholder?: string } = {},
  ) => (
    <div className="grid gap-1.5">
      <Label htmlFor={`mail-${k}`}>{label}</Label>
      <Input
        id={`mail-${k}`}
        type={opts.type ?? "text"}
        value={form[k]}
        placeholder={opts.placeholder}
        autoComplete="off"
        spellCheck={false}
        onChange={(e) => setForm({ ...form, [k]: e.target.value })}
        className="h-11 rounded-xl"
      />
    </div>
  );

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[90dvh] overflow-y-auto sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>{t("mailboxes.addTitle")}</DialogTitle>
          <DialogDescription>{t("mailboxes.hint")}</DialogDescription>
        </DialogHeader>
        <div className="grid gap-5">
          <MonitorsEditor kinds={kinds} value={monitors} onChange={setMonitors} />
          <LookbackSelect value={lookback} onChange={setLookback} />
          {signIn.length > 0 && (
            <div className="grid gap-2">
              {signIn.map((p) => (
                <Button
                  key={p}
                  type="button"
                  variant="outline"
                  className="h-11 rounded-full"
                  disabled={start.isPending || waiting}
                  onClick={() => signInWith(p)}
                >
                  <Mail />
                  {t("mailboxes.signInWith", { provider: t(`mailboxes.provider_${p}`) })}
                </Button>
              ))}
              {waiting && (
                <p className="flex items-center gap-2 text-sm text-muted-foreground">
                  <Loader2 className="size-4 animate-spin" />
                  {t("mailboxes.waitingSignIn")}
                </p>
              )}
              <p className="pt-2 text-sm text-muted-foreground">{t("mailboxes.orImap")}</p>
            </div>
          )}
          <form id="add-mailbox" className="grid gap-4" onSubmit={submit}>
            {field("address", t("mailboxes.address"), {
              type: "email",
              placeholder: "me@example.com",
            })}
            <div className="grid gap-1.5">
              {field("password", t("mailboxes.password"), { type: "password" })}
              <p className="text-sm text-muted-foreground">
                {preset?.appPassword ? t("mailboxes.appPasswordHint") : t("mailboxes.passwordHint")}
              </p>
            </div>
            <button
              type="button"
              className="flex w-fit items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
              aria-expanded={advanced || (!preset && !!form.address.includes("@"))}
              onClick={() => setAdvanced((a) => !a)}
            >
              <ChevronDown className={`size-4 ${advanced ? "rotate-180" : ""}`} />
              {t("mailboxes.advanced")}
            </button>
            {(advanced || (!preset && form.address.includes("@"))) && (
              <div className="grid gap-4 sm:grid-cols-[1fr_7rem]">
                {field("host", t("mailboxes.host"), {
                  placeholder: preset?.host ?? "imap.example.com",
                })}
                {field("port", t("mailboxes.port"))}
                <div className="grid gap-1.5">
                  {field("username", t("mailboxes.username"), { placeholder: form.address })}
                </div>
                {field("folder", t("mailboxes.folder"))}
              </div>
            )}
          </form>
        </div>
        <DialogFooter>
          <Button
            type="submit"
            form="add-mailbox"
            className="h-11 rounded-full px-5"
            disabled={create.isPending || !form.address.includes("@") || !form.password || !host}
          >
            {create.isPending ? <Loader2 className="animate-spin" /> : <Mail />}
            {create.isPending ? t("mailboxes.connecting") : t("mailboxes.connect")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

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
  const start = useStartMailSignIn();
  const [monitors, setMonitors] = useState<MailMonitor[]>(m.monitors);
  const [folder, setFolder] = useState(m.folder);
  const [password, setPassword] = useState("");
  useEffect(() => {
    if (open) {
      setMonitors(m.monitors.filter((x) => kinds.includes(x.kind)));
      setFolder(m.folder);
      setPassword("");
    }
  }, [open, m, kinds]);
  const save = (e: FormEvent) => {
    e.preventDefault();
    update.mutate(
      { id: m.id, body: { monitors, folder, password: password || null } },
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
      <DialogContent className="max-h-[90dvh] overflow-y-auto sm:max-w-xl">
        <DialogHeader>
          <DialogTitle className="truncate">
            {t("mailboxes.editTitle", { address: m.address })}
          </DialogTitle>
        </DialogHeader>
        <form id={`edit-${m.id}`} className="grid gap-5" onSubmit={save}>
          <MonitorsEditor kinds={kinds} value={monitors} onChange={setMonitors} />
          <div className="grid gap-1.5">
            <Label htmlFor={`folder-${m.id}`}>{t("mailboxes.folder")}</Label>
            <Input
              id={`folder-${m.id}`}
              value={folder}
              onChange={(e) => setFolder(e.target.value)}
              className="h-11 rounded-xl"
            />
          </div>
          {m.provider === "imap" ? (
            <div className="grid gap-1.5">
              <Label htmlFor={`pw-${m.id}`}>{t("mailboxes.newPassword")}</Label>
              <Input
                id={`pw-${m.id}`}
                type="password"
                autoComplete="off"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                className="h-11 rounded-xl"
              />
              <p className="text-sm text-muted-foreground">{t("mailboxes.newPasswordHint")}</p>
            </div>
          ) : (
            <Button
              type="button"
              variant="outline"
              className="h-11 w-fit rounded-full"
              disabled={start.isPending}
              onClick={() => {
                const w = window.open("about:blank", "_blank");
                start.mutate(
                  { provider: m.provider as MailProvider, body: { monitors, lookback_days: 0 } },
                  {
                    onSuccess: ({ url }) => {
                      if (w) w.location.href = url;
                      else window.location.href = url;
                    },
                    onError: (err) => {
                      w?.close();
                      toast.error(errorMessage(err, t));
                    },
                  },
                );
              }}
            >
              <Mail />
              {t("mailboxes.signInAgain")}
            </Button>
          )}
        </form>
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
