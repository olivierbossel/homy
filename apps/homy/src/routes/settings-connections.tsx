import {
  type CalendarAccount,
  type Connection,
  type ConnectionService,
  MAIL_ACCESS,
  type MailAccess,
  type OfferedProvider,
  type Space,
  useAddRemoteAddressBook,
  useAppEnabled,
  useCanManageFamilyBooks,
  useCheckConnection,
  useConnectionProviders,
  useConnections,
  useCreateConnection,
  useDeleteConnection,
  useMailboxes,
  usePollNextcloud,
  useRemoteAddressBooks,
  useStartConnectionSignIn,
  useStartNextcloud,
  useUpdateConnection,
} from "@homy/core";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import {
  BookUser,
  Check,
  ChevronDown,
  ChevronLeft,
  ExternalLink,
  Loader2,
  LogIn,
  Plus,
  RefreshCw,
  Settings2,
  SlidersHorizontal,
  Unplug,
} from "lucide-react";
import { type FormEvent, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { RemotePicker } from "@/apps/calendar/external";
import { ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { LookbackSelect, MailboxPanel, MonitorsEditor, useNewMonitors } from "@/components/mailbox";
import { SpacePicker } from "@/components/spaces";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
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
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { cn } from "@/lib/utils";
import { Section } from "./settings-ui";

const inTauri = () => "__TAURI_INTERNALS__" in window;

/** Open a provider's page: the system browser in the app, this tab in a browser. */
async function openPage(url: string, sameTab: boolean) {
  if (inTauri()) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
  } else if (sameTab) {
    window.location.assign(url);
  } else {
    window.open(url, "_blank", "noopener");
  }
}

/** A server on this machine speaks plain IMAP; any other needs TLS (the server checks too). */
const isLoopback = (host: string) => /^(localhost|127\.|\[?::1\]?$)/i.test(host.trim());

/** Where a browser sign-in comes back to: this page, which then says how it went. */
const returnTo = () => (inTauri() ? null : `${window.location.origin}/settings/connections`);

/** Settings → Connected accounts: the member's accounts and what each gives Homy. */
export function ConnectionsSettings() {
  const { t } = useTranslation();
  const [waiting, setWaiting] = useState(false);
  const list = useConnections(waiting);
  const providers = useConnectionProviders();
  const [connecting, setConnecting] = useState(false);
  const [managing, setManaging] = useState<Connection | null>(null);
  const [picking, setPicking] = useState<Connection | null>(null);
  const [pickingBooks, setPickingBooks] = useState<Connection | null>(null);
  const navigate = useNavigate();
  const search = useRouterState({
    select: (s) =>
      s.location.search as {
        connection?: string;
        connectionError?: string;
        connectionWarning?: string;
      },
  });
  // A list already shown stays when a refetch fails; only a first load shows the error.
  const loading = list.isPending || providers.isPending;
  const failed =
    (!list.data && list.isError && list.error) ||
    (!providers.data && providers.isError && providers.error) ||
    null;
  const calendarOn = useAppEnabled("calendar");
  const contactsOn = useAppEnabled("contacts");
  /** After connecting: calendars to add, then address books. */
  const pickFor = (c: Connection) => {
    if (c.calendar_account_id && calendarOn) setPicking(c);
    else if (c.services.includes("contacts") && contactsOn) setPickingBooks(c);
  };

  // Back from Google's or Microsoft's sign-in page.
  useEffect(() => {
    if (!search.connection && !search.connectionError) return;
    if (search.connectionError) toast.error(search.connectionError);
    if (search.connectionWarning) toast.warning(search.connectionWarning);
    if (search.connection) {
      const c = list.data?.find((x) => x.id === search.connection);
      if (!c) return; // wait for the list
      toast.success(t("connections.connected", { account: c.account }));
      if (c.calendar_account_id && calendarOn) setPicking(c);
      else if (c.services.includes("contacts") && contactsOn) setPickingBooks(c);
    }
    void navigate({ to: "/settings/$section", params: { section: "connections" }, replace: true });
  }, [search, list.data, navigate, t, calendarOn, contactsOn]);

  return (
    <Section title={t("connections.title")} hint={t("connections.hint")}>
      {loading ? (
        <div className="grid gap-4" aria-busy="true">
          <span className="sr-only">{t("connections.loading")}</span>
          <Skeleton className="h-16 rounded-2xl" />
          <Skeleton className="h-16 rounded-2xl" />
          <Skeleton className="h-11 w-44 rounded-full" />
        </div>
      ) : failed ? (
        <div
          className="grid justify-items-start gap-3"
          role="alert"
          data-testid="connections-error"
        >
          <p className="text-sm">{t("connections.loadFailed")}</p>
          <p className="text-sm text-muted-foreground">{errorMessage(failed, t)}</p>
          <Button
            variant="outline"
            className="h-11 rounded-full px-5"
            disabled={list.isFetching || providers.isFetching}
            onClick={() => {
              if (list.isError) void list.refetch();
              if (providers.isError) void providers.refetch();
            }}
          >
            <RefreshCw />
            {t("connections.retry")}
          </Button>
        </div>
      ) : (
        <div className="grid gap-4">
          {list.data?.length === 0 && (
            <p className="text-sm text-muted-foreground">{t("connections.empty")}</p>
          )}
          {list.data?.map((c) => (
            <ConnectionRow
              key={c.id}
              connection={c}
              onManage={() => setManaging(c)}
              onBooks={contactsOn ? () => setPickingBooks(c) : undefined}
              onWaiting={() => setWaiting(true)}
            />
          ))}
          {providers.data && providers.data.length > 0 ? (
            <Button
              variant="outline"
              className="h-11 w-fit rounded-full px-5"
              onClick={() => setConnecting(true)}
            >
              <Plus />
              {t("connections.connect")}
            </Button>
          ) : (
            providers.data && (
              <p className="text-sm text-muted-foreground">{t("connections.noProviders")}</p>
            )
          )}
        </div>
      )}
      {providers.data && (
        <ConnectDialog
          open={connecting}
          onOpenChange={(o) => {
            setConnecting(o);
            if (!o) setWaiting(false);
          }}
          providers={providers.data}
          known={list.data ?? []}
          onWaiting={() => setWaiting(true)}
          onConnected={(c) => {
            setWaiting(false);
            setConnecting(false);
            toast.success(t("connections.connected", { account: c.account }));
            pickFor(c);
          }}
        />
      )}
      {managing && (
        <ManageDialog
          connection={managing}
          offered={providers.data?.find((p) => p.id === managing.provider)?.services ?? []}
          onClose={() => setManaging(null)}
          onWaiting={() => setWaiting(true)}
        />
      )}
      {picking?.calendar_account_id && (
        <Dialog open onOpenChange={(o) => !o && setPicking(null)}>
          <DialogContent size="xl">
            <DialogHeader>
              <DialogTitle>{t("connections.pickCalendars")}</DialogTitle>
              <DialogDescription>{t("connections.pickCalendarsHint")}</DialogDescription>
            </DialogHeader>
            <DialogBody>
              <RemotePicker
                account={
                  {
                    id: picking.calendar_account_id,
                    provider: picking.provider,
                    display: picking.account,
                    status: picking.status,
                    created_at: picking.created_at,
                  } as CalendarAccount
                }
                onDone={() => {
                  const c = picking;
                  setPicking(null);
                  if (c.services.includes("contacts") && contactsOn) setPickingBooks(c);
                }}
              />
            </DialogBody>
          </DialogContent>
        </Dialog>
      )}
      {pickingBooks && (
        <Dialog open onOpenChange={(o) => !o && setPickingBooks(null)}>
          <DialogContent size="xl">
            <DialogHeader>
              <DialogTitle>{t("connections.pickBooks")}</DialogTitle>
              <DialogDescription>
                {t("connections.pickBooksHint", { account: pickingBooks.account })}
              </DialogDescription>
            </DialogHeader>
            <DialogBody>
              <BookPicker connection={pickingBooks} onDone={() => setPickingBooks(null)} />
            </DialogBody>
          </DialogContent>
        </Dialog>
      )}
    </Section>
  );
}

function StatusDot({ status }: { status: string }) {
  return (
    <span
      aria-hidden
      className={`size-2 shrink-0 rounded-full ${
        status === "ok" ? "bg-success" : status === "reauth" ? "bg-warning" : "bg-destructive"
      }`}
    />
  );
}

/** A provider's initial in a round tile: providers are named, not drawn. */
function ProviderMark({ name }: { name: string }) {
  return (
    <span
      aria-hidden
      className="grid size-10 shrink-0 place-items-center rounded-xl bg-secondary text-sm font-medium"
    >
      {name.slice(0, 1)}
    </span>
  );
}

function useSignInAgain(onWaiting: () => void) {
  const { t } = useTranslation();
  const start = useStartConnectionSignIn();
  return (c: Connection) =>
    start.mutate(
      {
        provider: c.provider,
        body: { services: c.services, connection_id: c.id, return_to: returnTo() },
      },
      {
        onSuccess: ({ url }) => {
          onWaiting();
          void openPage(url, true);
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
}

function ConnectionRow({
  connection: c,
  onManage,
  onBooks,
  onWaiting,
}: {
  connection: Connection;
  onManage: () => void;
  /** Contacts is on: pick the account's address books. */
  onBooks?: () => void;
  onWaiting: () => void;
}) {
  const { t } = useTranslation();
  const check = useCheckConnection();
  const remove = useDeleteConnection();
  const signInAgain = useSignInAgain(onWaiting);
  const oauth = c.auth === "oauth";
  const [editingMail, setEditingMail] = useState(false);
  // After "Check now", refresh the mail for a while so what it picked up shows when it's done.
  const [checkingUntil, setCheckingUntil] = useState(0);
  const [, tick] = useState(0);
  const checking = checkingUntil > Date.now();
  useEffect(() => {
    if (!checking) return;
    const id = setTimeout(() => tick((n) => n + 1), checkingUntil - Date.now());
    return () => clearTimeout(id);
  }, [checking, checkingUntil]);
  const doCheck = () =>
    check.mutate(c.id, {
      onSuccess: () => {
        toast.success(t("connections.checked", { account: c.account }));
        setCheckingUntil(Date.now() + 30_000);
      },
      onError: (e) => toast.error(errorMessage(e, t)),
    });
  const doRemove = () => {
    if (
      window.confirm(t("connections.disconnectConfirm", { account: c.account, provider: c.name }))
    )
      remove.mutate(c.id, {
        onSuccess: () => toast.success(t("connections.disconnected", { account: c.account })),
        onError: (e) => toast.error(errorMessage(e, t)),
      });
  };
  const actions = [
    { label: t("connections.checkNow"), icon: RefreshCw, onSelect: doCheck },
    { label: t("connections.manage"), icon: Settings2, onSelect: onManage },
    !!c.mailbox_id && {
      label: t("mailboxes.edit"),
      icon: SlidersHorizontal,
      onSelect: () => setEditingMail(true),
    },
    onBooks &&
      c.services.includes("contacts") && {
        label: t("connections.addressBooks"),
        icon: BookUser,
        onSelect: onBooks,
      },
    oauth && { label: t("connections.signInAgain"), icon: LogIn, onSelect: () => signInAgain(c) },
    {
      label: t("connections.disconnect"),
      icon: Unplug,
      onSelect: doRemove,
      destructive: true,
      separated: true,
    },
  ];
  return (
    <ItemMenu actions={actions}>
      <div className="grid gap-3 rounded-2xl border p-4" data-testid="connection">
        <div className="flex items-center gap-3">
          <ProviderMark name={c.name} />
          <div className="grid min-w-0 flex-1 gap-0.5">
            <p className="truncate font-medium">{c.account}</p>
            <p className="flex items-center gap-2 text-sm text-muted-foreground">
              <StatusDot status={c.status} />
              {c.name} · {t(`connections.status_${c.status}`)}
            </p>
          </div>
          <ItemMenuButton
            actions={actions}
            label={t("connections.actionsFor", { account: c.account })}
          />
        </div>
        {c.last_error && c.status !== "ok" && (
          <p className="text-sm text-destructive">{c.last_error}</p>
        )}
        <div className="flex flex-wrap items-center gap-2">
          {c.services.map((s) => (
            <Badge key={s} variant="secondary">
              {t(`connections.service_${s}`)}
            </Badge>
          ))}
          {c.services.includes("mail") && c.mail_agent_access !== "none" && (
            <Badge variant="outline" className="font-normal">
              {t("connections.accessBadge", {
                access: t(`connections.access_${c.mail_agent_access}`),
              })}
            </Badge>
          )}
          <div className="ml-auto flex gap-2">
            {oauth && c.status === "reauth" ? (
              <Button size="sm" className="rounded-full" onClick={() => signInAgain(c)}>
                <LogIn />
                {t("connections.signInAgain")}
              </Button>
            ) : (
              <Button
                size="sm"
                variant="outline"
                className="rounded-full"
                disabled={check.isPending}
                onClick={doCheck}
              >
                <RefreshCw />
                {t("connections.checkNow")}
              </Button>
            )}
          </div>
        </div>
        {c.mailbox_id && (
          <MailboxPanel
            mailboxId={c.mailbox_id}
            editing={editingMail}
            onEditing={setEditingMail}
            live={checking}
          />
        )}
      </div>
    </ItemMenu>
  );
}

// ---------------------------------------------------------------- shared form parts

function ServicesPicker({
  offered,
  value,
  onChange,
}: {
  offered: ConnectionService[];
  value: ConnectionService[];
  onChange: (v: ConnectionService[]) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <fieldset className="grid gap-2">
      <legend className="mb-1 text-sm font-medium">{t("connections.services")}</legend>
      {offered.map((s) => (
        <div key={s} className="flex items-start gap-3 rounded-xl border p-3">
          <Checkbox
            id={`${id}-${s}`}
            checked={value.includes(s)}
            onCheckedChange={(c) =>
              onChange(
                c
                  ? offered.filter((x) => x === s || value.includes(x))
                  : value.filter((x) => x !== s),
              )
            }
          />
          <Label variant="choice" htmlFor={`${id}-${s}`} className="grid gap-0.5">
            <span>{t(`connections.service_${s}`)}</span>
            <span className="font-normal text-muted-foreground">
              {t(`connections.service_${s}_hint`)}
            </span>
          </Label>
        </div>
      ))}
    </fieldset>
  );
}

function AccessPicker({
  value,
  onChange,
}: {
  value: MailAccess;
  onChange: (v: MailAccess) => void;
}) {
  const { t } = useTranslation();
  const name = useId();
  return (
    <fieldset className="grid gap-2">
      <legend className="mb-1 text-sm font-medium">{t("connections.access")}</legend>
      {MAIL_ACCESS.map((a) => (
        <label
          key={a}
          className="flex cursor-pointer items-start gap-3 rounded-xl border p-3 has-[:checked]:border-primary"
        >
          <input
            type="radio"
            name={name}
            value={a}
            checked={value === a}
            onChange={() => onChange(a)}
            className="mt-1 accent-primary"
          />
          <span className="grid gap-0.5 text-sm">
            <span className="font-medium">{t(`connections.access_${a}`)}</span>
            <span className="text-muted-foreground">{t(`connections.access_${a}_hint`)}</span>
          </span>
        </label>
      ))}
    </fieldset>
  );
}

function Field({
  id,
  label,
  value,
  onChange,
  type = "text",
  placeholder,
  hint,
}: {
  id: string;
  label: string;
  value: string;
  onChange: (v: string) => void;
  type?: string;
  placeholder?: string;
  hint?: React.ReactNode;
}) {
  return (
    <div className="grid gap-1.5">
      <Label htmlFor={id}>{label}</Label>
      <Input
        id={id}
        type={type}
        value={value}
        placeholder={placeholder}
        autoComplete="off"
        spellCheck={false}
        onChange={(e) => onChange(e.target.value)}
        className="h-11 rounded-xl"
      />
      {hint && <p className="text-sm text-muted-foreground">{hint}</p>}
    </div>
  );
}

// ---------------------------------------------------------------- connecting

function ConnectDialog({
  open,
  onOpenChange,
  providers,
  known,
  onWaiting,
  onConnected,
}: {
  open: boolean;
  onOpenChange: (o: boolean) => void;
  providers: OfferedProvider[];
  known: Connection[];
  onWaiting: () => void;
  onConnected: (c: Connection) => void;
}) {
  const { t } = useTranslation();
  const [provider, setProvider] = useState<OfferedProvider | null>(null);
  useEffect(() => {
    if (open) setProvider(null);
  }, [open]);
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent size="xl">
        <DialogHeader>
          <DialogTitle>{provider ? provider.name : t("connections.connectTitle")}</DialogTitle>
          <DialogDescription>
            {provider ? t("connections.hint") : t("connections.chooseProvider")}
          </DialogDescription>
        </DialogHeader>
        <DialogBody>
          {provider ? (
            <ConnectForm
              key={provider.id}
              provider={provider}
              known={known}
              onBack={() => setProvider(null)}
              onWaiting={onWaiting}
              onConnected={onConnected}
            />
          ) : (
            <ul className="grid gap-2 sm:grid-cols-2">
              {providers.map((p) => (
                <li key={p.id}>
                  <button
                    type="button"
                    className="flex w-full items-center gap-3 rounded-2xl border p-3 text-left transition-colors hover:bg-secondary"
                    onClick={() => setProvider(p)}
                  >
                    <ProviderMark name={p.name} />
                    <span className="grid gap-0.5">
                      <span className="font-medium">{p.name}</span>
                      <span className="text-sm text-muted-foreground">
                        {p.services.map((s) => t(`connections.service_${s}`)).join(" · ")}
                      </span>
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}

function ConnectForm({
  provider: p,
  known,
  onBack,
  onWaiting,
  onConnected,
}: {
  provider: OfferedProvider;
  known: Connection[];
  onBack: () => void;
  onWaiting: () => void;
  onConnected: (c: Connection) => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const kinds = useMailboxes().data?.kinds ?? [];
  const [services, setServices] = useState<ConnectionService[]>(p.services);
  const [access, setAccess] = useState<MailAccess>("none");
  const [monitors, setMonitors] = useNewMonitors(kinds);
  const [lookback, setLookback] = useState(0);
  const [account, setAccount] = useState("");
  const [password, setPassword] = useState("");
  const manual = p.auth === "manual";
  /** Proton Mail: Proton Mail Bridge serves the mail, with a password of its own. */
  const bridge = p.id === "proton";
  const [showServers, setShowServers] = useState(manual);
  const [imapHost, setImapHost] = useState(p.servers.imap?.host ?? "");
  const [imapPort, setImapPort] = useState(String(p.servers.imap?.port ?? 993));
  const [smtpHost, setSmtpHost] = useState(p.servers.smtp?.host ?? "");
  const [smtpPort, setSmtpPort] = useState(String(p.servers.smtp?.port ?? 465));
  const [caldav, setCaldav] = useState(p.servers.caldav ?? "");
  const [carddav, setCarddav] = useState(p.servers.carddav ?? "");
  const [nextcloud, setNextcloud] = useState("");
  const [waiting, setWaiting] = useState(false);
  const create = useCreateConnection();
  const start = useStartConnectionSignIn();
  const startNc = useStartNextcloud();
  const pollNc = usePollNextcloud();
  const mail = services.includes("mail");
  const mailOptions = { monitors, lookback_days: lookback };

  // A sign-in in the system browser (the app): the new account shows in the list.
  const before = useRef(new Set(known.map((c) => c.id)));
  useEffect(() => {
    if (!waiting || p.auth !== "oauth") return;
    const added = known.find((c) => !before.current.has(c.id));
    if (added) onConnected(added);
  }, [known, waiting, p.auth, onConnected]);

  const signIn = () =>
    start.mutate(
      {
        provider: p.id,
        body: {
          services,
          mail_agent_access: mail ? access : null,
          return_to: returnTo(),
          mail: mailOptions,
        },
      },
      {
        onSuccess: ({ url }) => {
          setWaiting(true);
          onWaiting();
          void openPage(url, true);
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );

  const loginFlow = () => {
    // Open the window now: one opened after a request is often blocked.
    const w = inTauri() ? null : window.open("about:blank", "_blank");
    startNc.mutate(
      { server: nextcloud.trim(), services },
      {
        onSuccess: async ({ login_url, flow }) => {
          if (w) w.location.href = login_url;
          else await openPage(login_url, false);
          setWaiting(true);
          const poll = () =>
            pollNc.mutate(flow, {
              onSuccess: (c) => {
                if (c) onConnected(c);
                else setTimeout(poll, 2000);
              },
              onError: (e) => {
                setWaiting(false);
                toast.error(errorMessage(e, t));
              },
            });
          poll();
        },
        onError: (e) => {
          w?.close();
          toast.error(errorMessage(e, t));
        },
      },
    );
  };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (p.auth === "oauth") return signIn();
    if (p.auth === "login_flow") return loginFlow();
    create.mutate(
      {
        provider: p.id,
        account: account.trim(),
        password,
        services,
        mail_agent_access: access,
        servers: {
          imap:
            mail && imapHost.trim()
              ? { host: imapHost.trim(), port: Number(imapPort), tls: !isLoopback(imapHost) }
              : null,
          smtp:
            mail && access === "send" && smtpHost.trim()
              ? { host: smtpHost.trim(), port: Number(smtpPort), tls: !isLoopback(smtpHost) }
              : null,
          caldav: services.includes("calendar") && caldav.trim() ? caldav.trim() : null,
          carddav: services.includes("contacts") && carddav.trim() ? carddav.trim() : null,
        },
        mail: { address: account.includes("@") ? account.trim() : null, ...mailOptions },
      },
      {
        onSuccess: onConnected,
        onError: (err) => toast.error(errorMessage(err, t)),
      },
    );
  };

  const busy = create.isPending || start.isPending || startNc.isPending || waiting;
  const ready =
    services.length > 0 &&
    (p.auth === "oauth" ||
      (p.auth === "login_flow" ? !!nextcloud.trim() : !!account.trim() && !!password));

  return (
    <form className="grid gap-5" onSubmit={submit} aria-label={p.name}>
      <ServicesPicker offered={p.services} value={services} onChange={setServices} />
      {mail && <AccessPicker value={access} onChange={setAccess} />}
      {mail && kinds.length > 0 && (
        <>
          <MonitorsEditor kinds={kinds} value={monitors} onChange={setMonitors} />
          <LookbackSelect value={lookback} onChange={setLookback} />
        </>
      )}
      {p.auth === "oauth" && (
        <p className="text-sm text-muted-foreground">
          {t("connections.signInHint", { provider: p.name })}
        </p>
      )}
      {p.auth === "login_flow" && (
        <Field
          id={`${id}-nc`}
          label={t("connections.nextcloudServer")}
          value={nextcloud}
          onChange={setNextcloud}
          placeholder="https://cloud.example.org"
          hint={t("connections.nextcloudHint")}
        />
      )}
      {(p.auth === "app_password" || manual) && (
        <>
          <Field
            id={`${id}-account`}
            label={t("connections.account")}
            value={account}
            onChange={setAccount}
            placeholder="me@example.com"
          />
          <Field
            id={`${id}-password`}
            label={
              manual
                ? t("connections.otherPassword")
                : bridge
                  ? t("connections.bridgePassword")
                  : t("connections.password")
            }
            type="password"
            value={password}
            onChange={setPassword}
            hint={
              manual ? null : (
                <>
                  {bridge ? t("connections.bridgeHint") : t("connections.passwordHint")}{" "}
                  {p.help_url && (
                    <a
                      href={p.help_url}
                      target="_blank"
                      rel="noreferrer"
                      className="inline-flex items-center gap-1 underline underline-offset-2"
                    >
                      {bridge ? t("connections.bridgeHelp") : t("connections.passwordHelp")}
                      <ExternalLink className="size-3" />
                    </a>
                  )}
                </>
              )
            }
          />
          {!manual && (
            <button
              type="button"
              className="flex w-fit items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
              aria-expanded={showServers}
              onClick={() => setShowServers((s) => !s)}
            >
              <ChevronDown
                className={cn("size-4 transition-transform", showServers && "rotate-180")}
              />
              {t("connections.servers")}
            </button>
          )}
          {showServers && (
            <div className="grid gap-4 sm:grid-cols-[1fr_7rem]">
              {mail && (
                <>
                  <Field
                    id={`${id}-imap`}
                    label={t("connections.imapHost")}
                    value={imapHost}
                    onChange={setImapHost}
                    placeholder="imap.example.com"
                  />
                  <Field
                    id={`${id}-port`}
                    label={t("connections.imapPort")}
                    value={imapPort}
                    onChange={setImapPort}
                  />
                </>
              )}
              {/* Only sending needs the outgoing server. */}
              {mail && access === "send" && (
                <>
                  <Field
                    id={`${id}-smtp`}
                    label={t("connections.smtpHost")}
                    value={smtpHost}
                    onChange={setSmtpHost}
                    placeholder="smtp.example.com"
                  />
                  <Field
                    id={`${id}-smtp-port`}
                    label={t("connections.smtpPort")}
                    value={smtpPort}
                    onChange={setSmtpPort}
                  />
                </>
              )}
              {services.includes("calendar") && (
                <div className="sm:col-span-2">
                  <Field
                    id={`${id}-caldav`}
                    label={t("connections.caldav")}
                    value={caldav}
                    onChange={setCaldav}
                    placeholder="https://dav.example.org/"
                  />
                </div>
              )}
              {services.includes("contacts") && (
                <div className="sm:col-span-2">
                  <Field
                    id={`${id}-carddav`}
                    label={t("connections.carddav")}
                    value={carddav}
                    onChange={setCarddav}
                    placeholder="https://dav.example.org/"
                  />
                </div>
              )}
            </div>
          )}
        </>
      )}
      {waiting && (
        <p className="flex items-center gap-2 text-sm text-muted-foreground" role="status">
          <Loader2 className="size-4 animate-spin" />
          {p.auth === "login_flow"
            ? t("connections.nextcloudWaiting")
            : t("connections.signInWaiting")}
        </p>
      )}
      <DialogFooter className="gap-2 sm:justify-between">
        <Button type="button" variant="ghost" className="h-11 rounded-full" onClick={onBack}>
          <ChevronLeft />
          {t("connections.back")}
        </Button>
        <Button type="submit" className="h-11 rounded-full px-5" disabled={busy || !ready}>
          {busy ? <Loader2 className="animate-spin" /> : <LogIn />}
          {p.auth === "oauth"
            ? t("connections.signInWith", { provider: p.name })
            : p.auth === "login_flow"
              ? t("connections.nextcloudOpen")
              : create.isPending
                ? t("connections.connecting")
                : t("connections.submit")}
        </Button>
      </DialogFooter>
    </form>
  );
}

// ---------------------------------------------------------------- managing

function ManageDialog({
  connection: c,
  offered,
  onClose,
  onWaiting,
}: {
  connection: Connection;
  offered: ConnectionService[];
  onClose: () => void;
  onWaiting: () => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const update = useUpdateConnection();
  const signInAgain = useSignInAgain(onWaiting);
  const start = useStartConnectionSignIn();
  const kinds = useMailboxes().data?.kinds ?? [];
  const choices = [...new Set([...c.services, ...offered])];
  const [services, setServices] = useState<ConnectionService[]>(c.services);
  const [access, setAccess] = useState<MailAccess>(c.mail_agent_access);
  const [password, setPassword] = useState("");
  const [monitors, setMonitors] = useNewMonitors(kinds);
  const oauth = c.auth === "oauth";
  const addingMail = services.includes("mail") && !c.services.includes("mail");

  const save = (e: FormEvent) => {
    e.preventDefault();
    update.mutate(
      {
        id: c.id,
        body: {
          services,
          mail_agent_access: access,
          password: password || null,
          mail: { monitors, lookback_days: 0 },
        },
      },
      {
        onSuccess: () => {
          toast.success(t("connections.saved"));
          onClose();
        },
        onError: (err) => {
          // A service the sign-in doesn't cover: sign in again for it.
          if (oauth && (err as { status?: number }).status === 409) {
            toast.info(t("connections.reauthNeeded"));
            start.mutate(
              {
                provider: c.provider,
                body: {
                  services,
                  connection_id: c.id,
                  mail_agent_access: access,
                  return_to: returnTo(),
                  mail: { monitors, lookback_days: 0 },
                },
              },
              {
                onSuccess: ({ url }) => {
                  onWaiting();
                  void openPage(url, true);
                },
                onError: (e2) => toast.error(errorMessage(e2, t)),
              },
            );
            return;
          }
          toast.error(errorMessage(err, t));
        },
      },
    );
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="xl">
        <DialogHeader>
          <DialogTitle className="truncate">
            {t("connections.manageTitle", { account: c.account })}
          </DialogTitle>
          <DialogDescription>{c.name}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          <form id={`${id}-manage`} className="grid gap-5" onSubmit={save}>
            <ServicesPicker offered={choices} value={services} onChange={setServices} />
            {services.includes("mail") && <AccessPicker value={access} onChange={setAccess} />}
            {addingMail && kinds.length > 0 && (
              <MonitorsEditor kinds={kinds} value={monitors} onChange={setMonitors} />
            )}
            {oauth ? (
              <Button
                type="button"
                variant="outline"
                className="h-11 w-fit rounded-full"
                onClick={() => signInAgain(c)}
              >
                <LogIn />
                {t("connections.signInAgain")}
              </Button>
            ) : (
              <Field
                id={`${id}-pw`}
                label={t("connections.newPassword")}
                type="password"
                value={password}
                onChange={setPassword}
                hint={t("connections.newPasswordHint")}
              />
            )}
          </form>
        </DialogBody>
        <DialogFooter>
          <Button
            type="submit"
            form={`${id}-manage`}
            className="h-11 rounded-full px-5"
            disabled={update.isPending || services.length === 0}
          >
            {update.isPending && <Loader2 className="animate-spin" />}
            {t("connections.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** The address books of a connection: add each to Homy, in the member's space or the Family's. */
function BookPicker({ connection: c, onDone }: { connection: Connection; onDone: () => void }) {
  const { t } = useTranslation();
  const manager = useCanManageFamilyBooks();
  const remote = useRemoteAddressBooks(c.id);
  const add = useAddRemoteAddressBook();
  const [space, setSpace] = useState<Space>("mine");
  const [adding, setAdding] = useState<string | null>(null);
  return (
    <div className="grid gap-5">
      {manager && <SpacePicker value={space} onChange={setSpace} />}
      {remote.isLoading ? (
        <Skeleton className="h-24 rounded-2xl" />
      ) : remote.isError ? (
        <p className="text-sm text-destructive" role="alert">
          {errorMessage(remote.error, t)}
        </p>
      ) : (remote.data ?? []).length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("connections.noBooks")}</p>
      ) : (
        <ul className="grid gap-1" aria-label={t("connections.addressBooks")}>
          {(remote.data ?? []).map((b) => (
            <li
              key={b.remote_id}
              className="flex items-center gap-3 rounded-row px-3 py-2 hover:bg-accent"
              data-testid="remote-book"
            >
              <BookUser className="size-4 shrink-0 text-muted-foreground" aria-hidden />
              <span className="min-w-0 flex-1">
                <span className="block truncate">{b.name}</span>
                {!b.writable && (
                  <span className="text-xs text-muted-foreground">
                    {t("connections.readOnlyBook")}
                  </span>
                )}
              </span>
              {b.address_book_id ? (
                <span className="flex items-center gap-1 text-sm text-muted-foreground">
                  <Check className="size-4" aria-hidden />
                  {t("connections.bookAdded")}
                </span>
              ) : (
                <Button
                  size="sm"
                  variant="outline"
                  className="rounded-full"
                  disabled={add.isPending}
                  aria-label={`${t("connections.addBook")}: ${b.name}`}
                  onClick={() => {
                    setAdding(b.remote_id);
                    add.mutate(
                      { id: c.id, body: { remote_id: b.remote_id, space } },
                      {
                        onSuccess: (book) =>
                          toast.success(t("connections.bookAddedToast", { name: book.name })),
                        onError: (e) => toast.error(errorMessage(e, t)),
                        onSettled: () => setAdding(null),
                      },
                    );
                  }}
                >
                  {adding === b.remote_id ? <Loader2 className="animate-spin" /> : <Plus />}
                  {t("connections.addBook")}
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
      <DialogFooter>
        <Button type="button" className="rounded-full" onClick={onDone}>
          {t("connections.done")}
        </Button>
      </DialogFooter>
    </div>
  );
}
