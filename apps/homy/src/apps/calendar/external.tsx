import {
  type Calendar,
  type CalendarAccount,
  type Color,
  formatDate,
  type OAuthProvider,
  oauthDoneUrl,
  type Space,
  useAddRemoteCalendar,
  useCalendarAccounts,
  useCanManageFamilyCalendars,
  useRemoteCalendars,
  useSession,
  useStartCalendarOAuth,
  useSyncCalendarAccount,
} from "@homy/core";
import { AlertCircle, Check, Link2, Loader2, LogIn, Plus, RefreshCw } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { UserSettingsLink } from "@/components/app-settings-link";
import { ColorSquare } from "@/components/color-picker";
import { SpacePicker } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { DialogFooter } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";

function useServer(): string {
  return useSession((s) => s.serverUrl) || window.location.origin;
}

const inTauri = () => "__TAURI_INTERNALS__" in window;

/** Send the member to a meeting provider's sign-in page (Zoom, or Teams on a Microsoft account).
 * In a browser the page comes back to Calendar; in the app, sign-in happens in the system browser.
 * Calendars themselves come from connected accounts (Settings → Connected accounts). */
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

/**
 * Calendars come from a connected account: pick one of the member's accounts that has calendars,
 * or go to Settings → Connected accounts to connect one.
 */
export function AccountPicker({
  onPick,
  onCancel,
}: {
  onPick: (a: CalendarAccount) => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation();
  const accounts = useCalendarAccounts();
  const list = (accounts.data ?? []).filter((a) => a.provider !== "ics");
  return (
    <div className="grid gap-4">
      {accounts.isLoading ? (
        <Skeleton className="h-11 rounded-xl" />
      ) : list.length === 0 ? (
        <p className="text-sm text-muted-foreground">{t("calendar.external.noAccount")}</p>
      ) : (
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
        </div>
      )}
      <DialogFooter>
        <Button type="button" variant="ghost" className="rounded-full" onClick={onCancel}>
          {t("calendar.cancel")}
        </Button>
        <Button asChild variant="outline" className="rounded-full">
          <UserSettingsLink section="connections">
            <Link2 />
            {t("calendar.external.connectAccount")}
          </UserSettingsLink>
        </Button>
      </DialogFooter>
    </div>
  );
}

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
              className="flex items-center gap-3 rounded-row px-3 py-2 hover:bg-accent"
              data-testid="remote-calendar"
            >
              <ColorSquare color={r.color} />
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
                        color: r.color as Color,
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
/** The account an external calendar syncs with; the account itself is managed in Settings →
 * Connected accounts (sign in again, disconnect). */
export function ExternalSection({ c }: { c: Calendar }) {
  const { t, i18n } = useTranslation();
  const accounts = useCalendarAccounts();
  const account = accounts.data?.find((a) => a.id === c.account_id);
  const sync = useSyncCalendarAccount();
  if (!c.account_id) return null;
  if (!account) return accounts.isLoading ? <Skeleton className="h-20 rounded-2xl" /> : null;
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
        {account.status !== "reauth" && (
          <Button
            variant="outline"
            className="h-(--control-sm) rounded-full px-4"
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
            asChild
            variant={account.status === "reauth" ? "default" : "ghost"}
            className="h-(--control-sm) rounded-full px-4"
          >
            <UserSettingsLink section="connections">
              {account.status === "reauth" ? <LogIn /> : <Link2 />}
              {account.status === "reauth"
                ? t("calendar.external.signInAgainThere")
                : t("calendar.external.manageAccount")}
            </UserSettingsLink>
          </Button>
        )}
      </div>
    </section>
  );
}
