import {
  type Calendar,
  type CalendarAccount,
  type CalendarColor,
  type CalendarOAuthProvider,
  formatDate,
  type OAuthProvider,
  oauthDoneUrl,
  type Space,
  useAddRemoteCalendar,
  useCalendarAccounts,
  useCalendarProviders,
  useCanManageFamilyCalendars,
  useConnectCaldav,
  useDeleteCalendarAccount,
  useRemoteCalendars,
  useSession,
  useStartCalendarOAuth,
  useSyncCalendarAccount,
} from "@homy/core";
import { AlertCircle, Check, Loader2, LogIn, Plus, RefreshCw, Unplug } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { SpacePicker } from "@/components/spaces";
import { Button } from "@/components/ui/button";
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
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { CalendarDot } from "./calendars";

export type ExternalSource = "caldav" | "google" | "microsoft" | "ics";

const PROVIDER_NAMES: Record<CalendarOAuthProvider, string> = {
  google: "Google",
  microsoft: "Microsoft",
};

function useServer(): string {
  return useSession((s) => s.serverUrl) || window.location.origin;
}

const inTauri = () => "__TAURI_INTERNALS__" in window;

/** Send the member to Google's or Microsoft's sign-in page. In a browser the page comes back to
 * Calendar with `?calendarAccount=`; in the app, sign-in happens in the system browser. */
export function useOAuthSignIn() {
  const { t } = useTranslation();
  const server = useServer();
  const start = useStartCalendarOAuth();
  const signIn = (provider: OAuthProvider, accountId?: string, opts?: { teams?: boolean }) => {
    const app = inTauri();
    start.mutate(
      {
        provider,
        server_url: server,
        return_to: app ? oauthDoneUrl(server) : `${window.location.origin}/calendar`,
        account_id: accountId ?? null,
        teams: opts?.teams ?? false,
      },
      {
        onSuccess: async ({ url }) => {
          if (app) {
            const { openUrl } = await import("@tauri-apps/plugin-opener");
            await openUrl(url);
            toast.info(t("calendar.external.signInBrowser"));
          } else {
            window.location.assign(url);
          }
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  };
  return { signIn, pending: start.isPending };
}

// ---------------------------------------------------------------- new calendar forms

function Field({
  id,
  label,
  hint,
  ...props
}: { id: string; label: string; hint?: string } & React.ComponentProps<"input">) {
  return (
    <div className="grid gap-2">
      <Label htmlFor={id}>{label}</Label>
      <Input id={id} className="h-11 rounded-xl" {...props} />
      {hint && <p className="text-xs text-muted-foreground">{hint}</p>}
    </div>
  );
}

export function IcsFields({ url, onUrl }: { url: string; onUrl: (v: string) => void }) {
  const { t } = useTranslation();
  const id = useId();
  return (
    <Field
      id={id}
      label={t("calendar.external.url")}
      hint={t("calendar.external.icsUrlHint")}
      type="url"
      inputMode="url"
      placeholder="webcal://…"
      autoFocus
      value={url}
      onChange={(e) => onUrl(e.target.value)}
    />
  );
}

/** Accounts of one provider the member already connected, to add more of their calendars. */
function ExistingAccounts({
  provider,
  onPick,
}: {
  provider: ExternalSource;
  onPick: (a: CalendarAccount) => void;
}) {
  const { t } = useTranslation();
  const list = (useCalendarAccounts().data ?? []).filter((a) => a.provider === provider);
  if (list.length === 0) return null;
  return (
    <div className="grid gap-2">
      <p className="text-sm font-medium">{t("calendar.external.useAccount")}</p>
      <ul className="grid gap-1">
        {list.map((a) => (
          <li key={a.id}>
            <Button
              type="button"
              variant="outline"
              className="h-11 w-full justify-start rounded-xl"
              onClick={() => onPick(a)}
            >
              {a.status === "ok" ? <Check /> : <AlertCircle className="text-destructive" />}
              <span className="truncate">{a.display}</span>
            </Button>
          </li>
        ))}
      </ul>
      <p className="mt-2 text-sm font-medium">{t("calendar.external.orNew")}</p>
    </div>
  );
}

/** Connect a CalDAV account, then pick its calendars. */
export function CaldavConnect({
  onConnected,
  onCancel,
}: {
  onConnected: (a: CalendarAccount) => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const connect = useConnectCaldav();
  const [url, setUrl] = useState("");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  return (
    <form
      className="grid gap-5"
      onSubmit={(e) => {
        e.preventDefault();
        if (!url.trim() || !username.trim() || !password) {
          toast.error(t("validation.required"));
          return;
        }
        connect.mutate(
          { url, username, password },
          {
            onSuccess: (a) => {
              toast.success(t("calendar.external.connected"));
              onConnected(a);
            },
            onError: (e) => toast.error(errorMessage(e, t)),
          },
        );
      }}
    >
      <ExistingAccounts provider="caldav" onPick={onConnected} />
      <Field
        id={`${ids}-url`}
        label={t("calendar.external.url")}
        hint={t("calendar.external.caldavUrlHint")}
        type="url"
        inputMode="url"
        placeholder="https://"
        autoFocus
        value={url}
        onChange={(e) => setUrl(e.target.value)}
      />
      <Field
        id={`${ids}-user`}
        label={t("calendar.external.username")}
        autoComplete="username"
        value={username}
        onChange={(e) => setUsername(e.target.value)}
      />
      <Field
        id={`${ids}-password`}
        label={t("calendar.external.password")}
        hint={t("calendar.external.passwordHint")}
        type="password"
        autoComplete="current-password"
        value={password}
        onChange={(e) => setPassword(e.target.value)}
      />
      <DialogFooter>
        <Button type="button" variant="ghost" className="rounded-full" onClick={onCancel}>
          {t("calendar.cancel")}
        </Button>
        <Button type="submit" className="rounded-full" disabled={connect.isPending}>
          {connect.isPending && <Loader2 className="animate-spin" />}
          {t("calendar.external.connect")}
        </Button>
      </DialogFooter>
    </form>
  );
}

/** Google or Microsoft: sign in on the provider's page, or reuse a connected account. */
export function OAuthConnect({
  provider,
  onPick,
  onCancel,
}: {
  provider: CalendarOAuthProvider;
  onPick: (a: CalendarAccount) => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const available = useCalendarProviders().data?.[provider] ?? false;
  const { signIn, pending } = useOAuthSignIn();
  const name = PROVIDER_NAMES[provider];
  return (
    <div className="grid gap-5">
      <ExistingAccounts provider={provider} onPick={onPick} />
      {available ? (
        <p className="text-sm text-muted-foreground">
          {t("calendar.external.signInHint", { provider: name })}
        </p>
      ) : (
        <p className="text-sm text-muted-foreground">
          {t("calendar.external.notConfiguredHint", { provider: name })}
        </p>
      )}
      <DialogFooter>
        <Button type="button" variant="ghost" className="rounded-full" onClick={onCancel}>
          {t("calendar.cancel")}
        </Button>
        <Button
          type="button"
          className="rounded-full"
          disabled={!available || pending}
          onClick={() => signIn(provider)}
        >
          {pending ? <Loader2 className="animate-spin" /> : <LogIn />}
          {t("calendar.external.signIn", { provider: name })}
        </Button>
      </DialogFooter>
    </div>
  );
}

/** The calendars of a connected account, each added to Homy with one tap. */
export function RemotePicker({
  account,
  onDone,
}: {
  account: CalendarAccount;
  onDone: () => void;
}) {
  const { t } = useTranslation();
  const manager = useCanManageFamilyCalendars();
  const remote = useRemoteCalendars(account.id);
  const add = useAddRemoteCalendar();
  const [space, setSpace] = useState<Space>("mine");
  const [adding, setAdding] = useState<string | null>(null);
  return (
    <div className="grid gap-5">
      <p className="text-sm text-muted-foreground">
        {t("calendar.external.pickHint", { account: account.display })}
      </p>
      {manager && <SpacePicker value={space} onChange={setSpace} />}
      {remote.isLoading ? (
        <Skeleton className="h-24 rounded-2xl" />
      ) : remote.isError ? (
        <p className="text-sm text-destructive" role="alert">
          {errorMessage(remote.error, t)}
        </p>
      ) : (remote.data ?? []).length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("calendar.external.none")}</p>
      ) : (
        <ul className="grid gap-1" aria-label={t("calendar.external.pick", { account: "" })}>
          {(remote.data ?? []).map((r) => (
            <li
              key={r.remote_id}
              className="flex items-center gap-3 rounded-2xl px-3 py-2 hover:bg-accent"
              data-testid="remote-calendar"
            >
              <CalendarDot color={r.color} />
              <span className="min-w-0 flex-1">
                <span className="block truncate">{r.name}</span>
                {!r.writable && (
                  <span className="text-xs text-muted-foreground">
                    {t("calendar.external.readOnly")}
                  </span>
                )}
              </span>
              {r.calendar_id ? (
                <span className="flex items-center gap-1 text-sm text-muted-foreground">
                  <Check className="size-4" aria-hidden />
                  {t("calendar.external.added")}
                </span>
              ) : (
                <Button
                  size="sm"
                  variant="outline"
                  className="rounded-full"
                  disabled={add.isPending}
                  aria-label={`${t("calendar.external.add")}: ${r.name}`}
                  onClick={() => {
                    setAdding(r.remote_id);
                    add.mutate(
                      {
                        accountId: account.id,
                        remote_id: r.remote_id,
                        color: r.color as CalendarColor,
                        space,
                      },
                      {
                        onSuccess: (c) =>
                          toast.success(t("calendar.external.addedToast", { name: c.name })),
                        onError: (e) => toast.error(errorMessage(e, t)),
                        onSettled: () => setAdding(null),
                      },
                    );
                  }}
                >
                  {adding === r.remote_id ? <Loader2 className="animate-spin" /> : <Plus />}
                  {t("calendar.external.add")}
                </Button>
              )}
            </li>
          ))}
        </ul>
      )}
      <DialogFooter>
        <Button type="button" className="rounded-full" onClick={onDone}>
          {t("calendar.external.done")}
        </Button>
      </DialogFooter>
    </div>
  );
}

// ---------------------------------------------------------------- settings

/** Where an external calendar comes from: its account, sync state and actions. */
export function ExternalSection({
  c,
  onDisconnected,
}: {
  c: Calendar;
  onDisconnected: () => void;
}) {
  const { t, i18n } = useTranslation();
  const accounts = useCalendarAccounts();
  const account = accounts.data?.find((a) => a.id === c.account_id);
  const sync = useSyncCalendarAccount();
  const { signIn, pending } = useOAuthSignIn();
  const [disconnecting, setDisconnecting] = useState(false);
  if (!c.account_id) return null;
  if (!account) return accounts.isLoading ? <Skeleton className="h-20 rounded-2xl" /> : null;
  const oauth = account.provider === "google" || account.provider === "microsoft";
  const synced = c.synced_at
    ? t("calendar.external.lastSync", {
        date: formatDate(c.synced_at, i18n.language, {
          day: "numeric",
          month: "short",
          hour: "2-digit",
          minute: "2-digit",
        }),
      })
    : t("calendar.external.neverSynced");
  return (
    <section
      className="grid gap-3 rounded-2xl border p-4"
      aria-label={t("calendar.external.account")}
    >
      <div className="grid gap-0.5">
        <p className="text-xs font-medium text-muted-foreground uppercase">
          {t("calendar.external.account")}
        </p>
        <p className="truncate font-medium">{account.display}</p>
        <p className="text-sm text-muted-foreground">{synced}</p>
      </div>
      {account.status === "reauth" ? (
        <p className="text-sm text-destructive" role="alert">
          {t("calendar.external.reauth", { account: account.display })}
        </p>
      ) : (
        c.sync_error && (
          <p className="text-sm text-destructive" role="alert">
            {t("calendar.external.syncError", { error: c.sync_error })}
          </p>
        )
      )}
      <div className="flex flex-wrap gap-2">
        {oauth && account.status === "reauth" ? (
          <Button
            className="h-10 rounded-full px-4"
            disabled={pending}
            onClick={() => signIn(account.provider as OAuthProvider, account.id)}
          >
            <LogIn />
            {t("calendar.external.signInAgain")}
          </Button>
        ) : (
          <Button
            variant="outline"
            className="h-10 rounded-full px-4"
            disabled={sync.isPending}
            onClick={() =>
              sync.mutate(account.id, {
                onSuccess: () => toast.success(t("calendar.external.synced")),
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            <RefreshCw className={sync.isPending ? "animate-spin" : undefined} />
            {sync.isPending ? t("calendar.external.syncing") : t("calendar.external.syncNow")}
          </Button>
        )}
        {account.provider !== "ics" && (
          <Button
            variant="ghost"
            className="h-10 rounded-full px-4 text-destructive hover:text-destructive"
            onClick={() => setDisconnecting(true)}
          >
            <Unplug />
            {t("calendar.external.disconnect")}
          </Button>
        )}
      </div>
      <DisconnectDialog
        account={disconnecting ? account : null}
        onClose={() => setDisconnecting(false)}
        onDone={onDisconnected}
      />
    </section>
  );
}

function DisconnectDialog({
  account,
  onClose,
  onDone,
}: {
  account: CalendarAccount | null;
  onClose: () => void;
  onDone: () => void;
}) {
  const { t } = useTranslation();
  const del = useDeleteCalendarAccount();
  return (
    <Dialog open={!!account} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>
            {t("calendar.external.disconnectConfirm", { account: account?.display ?? "" })}
          </DialogTitle>
          <DialogDescription>
            {t("calendar.external.disconnectHint", { account: account?.display ?? "" })}
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="ghost" className="rounded-full" onClick={onClose}>
            {t("calendar.cancel")}
          </Button>
          <Button
            variant="destructive"
            className="rounded-full"
            disabled={del.isPending}
            onClick={async () => {
              if (!account) return;
              try {
                await del.mutateAsync(account.id);
                toast.success(t("calendar.external.disconnected"));
                onClose();
                onDone();
              } catch (e) {
                toast.error(errorMessage(e, t));
              }
            }}
          >
            {t("calendar.external.disconnect")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
