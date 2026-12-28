import {
  formatBytes,
  formatDate,
  type ProviderSetting,
  type Schemas,
  useConnectionSettings,
  useDeleteInstanceHousehold,
  useInstanceAbout,
  useInstanceHouseholds,
  useInstanceSettings,
  useInstanceUsers,
  useMe,
  useRemoveOAuthClient,
  useSetConnectionProvider,
  useSetOAuthClient,
  useSetUserAdmin,
  useUpdateInstanceSettings,
} from "@homy/core";
import { Navigate, useNavigate, useSearch } from "@tanstack/react-router";
import { Loader2, Trash2 } from "lucide-react";
import { type FormEvent, type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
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
import { Skeleton } from "@/components/ui/skeleton";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { errorMessage } from "@/lib/errors";
import { AdminLogsPanel } from "./admin-logs";
import { ModelsPanel } from "./admin-models";
import { RemoteAccessPanel } from "./admin-remote";

const TABS = ["households", "users", "models", "remote", "logs", "settings"] as const;
type Tab = (typeof TABS)[number];

/** `?tab=models` opens the installation on a tab. */
export const adminSearch = (s: Record<string, unknown>): { tab?: Tab } => {
  const tab = TABS.find((k) => k === s.tab);
  return tab ? { tab } : {};
};

/** The installation admin area: households, users and settings. Admins only. */
export function AdminPage() {
  const { t } = useTranslation();
  const me = useMe();
  // The address holds the tab, so a tab chosen while the page still opens is kept.
  const { tab }: { tab?: Tab } = useSearch({ strict: false });
  const navigate = useNavigate();
  if (me.data && !me.data.is_admin) return <Navigate to="/" />;
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <div className="px-2 pt-4 pb-2 lg:pt-10">
        <h1 className="text-4xl font-light tracking-tight">{t("admin.title")}</h1>
        <p className="mt-2 max-w-prose text-sm text-muted-foreground">{t("admin.hint")}</p>
      </div>
      <Tabs
        value={tab ?? "households"}
        onValueChange={(k) =>
          void navigate({ to: "/admin", search: { tab: k as Tab }, replace: true })
        }
        className="min-w-0 gap-4"
      >
        <TabsList className="w-fit max-w-full justify-start overflow-x-auto rounded-full bg-secondary p-1 ring-1 ring-border [scrollbar-width:none]">
          {TABS.map((k) => (
            <TabsTrigger key={k} value={k} className="shrink-0">
              {t(`admin.${k}`)}
            </TabsTrigger>
          ))}
        </TabsList>
        <TabsContent value="households">
          <Households />
        </TabsContent>
        <TabsContent value="users">
          <Users />
        </TabsContent>
        <TabsContent value="models">
          <ModelsPanel />
        </TabsContent>
        <TabsContent value="remote">
          <RemoteAccessPanel />
        </TabsContent>
        <TabsContent value="logs" className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
          <AdminLogsPanel />
        </TabsContent>
        <TabsContent value="settings" className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
          <AboutPanel />
          <InstanceSettingsPanel />
          <ConnectedServicesPanel />
        </TabsContent>
      </Tabs>
    </div>
  );
}

function Panel({ children }: { children: ReactNode }) {
  return (
    <section className="panel relative max-w-5xl overflow-x-auto p-3 sm:p-5">{children}</section>
  );
}

const th = "px-3 py-2 text-left text-xs font-medium text-muted-foreground whitespace-nowrap";
const td = "px-3 py-4 align-middle";

function Loading() {
  return (
    <div className="grid gap-2 p-2">
      <Skeleton className="h-10" />
      <Skeleton className="h-10" />
    </div>
  );
}

function Households() {
  const { t, i18n } = useTranslation();
  const households = useInstanceHouseholds();
  const [deleting, setDeleting] = useState<Schemas["HouseholdSummary"] | null>(null);
  return (
    <Panel>
      {!households.data ? (
        <Loading />
      ) : (
        <table className="w-full text-sm">
          <caption className="sr-only">{t("admin.households")}</caption>
          <thead>
            <tr className="border-b border-border">
              <th className={th}>{t("admin.name")}</th>
              <th className={th}>{t("admin.owner")}</th>
              <th className={`${th} text-right`}>{t("admin.members")}</th>
              <th className={`${th} text-right`}>{t("admin.storage")}</th>
              <th className={`${th} text-right`}>{t("admin.apps")}</th>
              <th className={th}>{t("admin.created")}</th>
              <th className={th}>
                <span className="sr-only">{t("admin.delete")}</span>
              </th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border">
            {households.data.map((h) => (
              <tr key={h.id}>
                <td className={`${td} font-medium`}>{h.name}</td>
                <td className={td}>
                  {h.owner_name ? (
                    <>
                      <span className="block">{h.owner_name}</span>
                      <span className="block text-xs text-muted-foreground">{h.owner_email}</span>
                    </>
                  ) : (
                    <span className="text-muted-foreground">{t("admin.noOwner")}</span>
                  )}
                </td>
                <td className={`${td} text-right tabular-nums`}>{h.members}</td>
                <td className={`${td} text-right tabular-nums whitespace-nowrap`}>
                  {formatBytes(h.storage_bytes, i18n.language)}
                </td>
                <td className={`${td} text-right tabular-nums`}>{h.apps}</td>
                <td className={`${td} whitespace-nowrap text-muted-foreground`}>
                  {formatDate(h.created_at, i18n.language)}
                </td>
                <td className={`${td} text-right`}>
                  <Button
                    variant="ghost"
                    size="icon"
                    className="rounded-full text-muted-foreground hover:text-destructive"
                    aria-label={`${t("admin.delete")} ${h.name}`}
                    onClick={() => setDeleting(h)}
                  >
                    <Trash2 />
                  </Button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {deleting && <DeleteHouseholdDialog household={deleting} onClose={() => setDeleting(null)} />}
    </Panel>
  );
}

function DeleteHouseholdDialog({
  household,
  onClose,
}: {
  household: Schemas["HouseholdSummary"];
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const remove = useDeleteInstanceHousehold();
  const [typed, setTyped] = useState("");
  const matches = typed.trim() === household.name.trim();
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (!matches) return;
            remove.mutateAsync(household.id).then(
              () => {
                toast.success(t("admin.deleted", { name: household.name }));
                onClose();
              },
              (err) => toast.error(errorMessage(err, t)),
            );
          }}
        >
          <DialogHeader>
            <DialogTitle>{t("admin.deleteTitle", { name: household.name })}</DialogTitle>
            <DialogDescription>
              {t("admin.deleteHint", { count: household.members })}
            </DialogDescription>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="admin-delete-confirm">
              {t("admin.deleteConfirm", { name: household.name })}
            </Label>
            <Input
              id="admin-delete-confirm"
              value={typed}
              autoComplete="off"
              onChange={(e) => setTyped(e.target.value)}
              autoFocus
            />
          </div>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              {t("admin.cancel")}
            </Button>
            <Button type="submit" variant="destructive" disabled={!matches || remove.isPending}>
              {remove.isPending && <Loader2 className="animate-spin" />}
              {t("admin.deleteAction")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function Users() {
  const { t, i18n } = useTranslation();
  const users = useInstanceUsers();
  const me = useMe().data;
  const setAdmin = useSetUserAdmin();
  return (
    <Panel>
      {!users.data ? (
        <Loading />
      ) : (
        <table className="w-full text-sm">
          <caption className="sr-only">{t("admin.users")}</caption>
          <thead>
            <tr className="border-b border-border">
              <th className={th}>{t("admin.name")}</th>
              <th className={th}>{t("admin.email")}</th>
              <th className={`${th} text-right`}>{t("admin.memberOf")}</th>
              <th className={th}>{t("admin.created")}</th>
              <th className={th}>{t("admin.admin")}</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-border">
            {users.data.map((u) => (
              <tr key={u.id}>
                <td className={`${td} font-medium`}>
                  {u.name}
                  {u.id === me?.user.id && (
                    <Badge variant="secondary" className="ml-2">
                      {t("admin.you")}
                    </Badge>
                  )}
                </td>
                <td className={`${td} text-muted-foreground`}>{u.email}</td>
                <td className={`${td} text-right tabular-nums`}>{u.households}</td>
                <td className={`${td} whitespace-nowrap text-muted-foreground`}>
                  {formatDate(u.created_at, i18n.language)}
                </td>
                <td className={td}>
                  <Switch
                    checked={u.is_admin}
                    aria-label={t("admin.adminOf", { name: u.name })}
                    disabled={setAdmin.isPending}
                    onCheckedChange={(isAdmin) =>
                      setAdmin.mutate(
                        { id: u.id, isAdmin },
                        { onError: (err) => toast.error(errorMessage(err, t)) },
                      )
                    }
                  />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Panel>
  );
}

function InstanceSettingsPanel() {
  const { t } = useTranslation();
  const settings = useInstanceSettings().data;
  const update = useUpdateInstanceSettings();
  const save = (body: Schemas["UpdateInstanceSettings"]) =>
    update.mutate(body, {
      onSuccess: () => toast.success(t("admin.saved")),
      onError: (err) => toast.error(errorMessage(err, t)),
    });
  if (!settings)
    return (
      <section className="panel max-w-3xl p-(--panel-pad)">
        <Loading />
      </section>
    );
  return (
    <section className="panel grid max-w-3xl gap-6 p-(--panel-pad) sm:grid-cols-2">
      <div className="grid gap-2">
        <Label htmlFor="signup">{t("admin.signup")}</Label>
        <Select
          value={settings.signup}
          onValueChange={(v) => save({ signup: v as Schemas["Signup"] })}
        >
          <SelectTrigger id="signup" className="h-11 w-full rounded-xl">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="open">{t("admin.signupOpen")}</SelectItem>
            <SelectItem value="invite_only">{t("admin.signupInvite")}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div className="grid gap-2">
        <Label htmlFor="creation">{t("admin.creation")}</Label>
        <Select
          value={settings.household_creation}
          onValueChange={(v) => save({ household_creation: v as Schemas["HouseholdCreation"] })}
        >
          <SelectTrigger id="creation" className="h-11 w-full rounded-xl">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="anyone">{t("admin.creationAnyone")}</SelectItem>
            <SelectItem value="admins">{t("admin.creationAdmins")}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div className="grid gap-2">
        <Label htmlFor="external-storage">{t("admin.externalStorage")}</Label>
        <Select
          value={settings.external_storage}
          onValueChange={(v) => save({ external_storage: v as Schemas["ExternalStorage"] })}
        >
          <SelectTrigger id="external-storage" className="h-11 w-full rounded-xl">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="owners">{t("admin.externalOwners")}</SelectItem>
            <SelectItem value="admins">{t("admin.externalAdmins")}</SelectItem>
            <SelectItem value="off">{t("admin.externalOff")}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div className="flex items-start justify-between gap-4 sm:col-span-2">
        <div className="grid gap-1">
          <Label variant="choice" htmlFor="private-networks">
            {t("admin.privateNetworks")}
          </Label>
          <p className="text-sm text-muted-foreground">{t("admin.privateNetworksHint")}</p>
        </div>
        <Switch
          id="private-networks"
          checked={settings.storage_private_networks}
          onCheckedChange={(v) => save({ storage_private_networks: v })}
        />
      </div>
    </section>
  );
}

/** Version, database and the last backup made before an update. */
function AboutPanel() {
  const { t, i18n } = useTranslation();
  const about = useInstanceAbout().data;
  if (!about)
    return (
      <section className="panel max-w-3xl p-(--panel-pad)">
        <Loading />
      </section>
    );
  const backup = about.last_update_backup;
  const behind = about.schema_version < about.latest_schema_version;
  return (
    <section className="panel grid max-w-3xl gap-6 p-(--panel-pad)" data-testid="instance-about">
      <div className="grid gap-1">
        <h2 className="text-lg font-medium">{t("admin.about.title")}</h2>
        <p className="text-sm text-muted-foreground">{t("admin.about.hint")}</p>
      </div>
      <dl className="grid gap-4 sm:grid-cols-3">
        <div className="grid gap-1">
          <dt className="text-xs text-muted-foreground">{t("admin.about.version")}</dt>
          <dd className="font-medium tabular-nums" data-testid="about-version">
            {about.version}
          </dd>
        </div>
        <div className="grid gap-1">
          <dt className="text-xs text-muted-foreground">{t("admin.about.schema")}</dt>
          <dd className="flex items-center gap-2 font-medium tabular-nums">
            {about.schema_version}
            {behind && <Badge variant="secondary">{t("admin.about.behind")}</Badge>}
          </dd>
        </div>
        <div className="grid gap-1">
          <dt className="text-xs text-muted-foreground">{t("admin.about.database")}</dt>
          <dd className="font-medium" data-testid="about-database">
            {about.database === "built-in"
              ? t("admin.about.databaseBuiltIn")
              : t("admin.about.databaseExternal")}
          </dd>
        </div>
        <div className="grid gap-1 sm:col-span-3">
          <dt className="text-xs text-muted-foreground">{t("admin.about.lastBackup")}</dt>
          {backup ? (
            <dd className="grid gap-1">
              <span className="font-medium">
                {formatDate(backup.created_at, i18n.language)} ·{" "}
                {formatBytes(backup.size_bytes, i18n.language)}
              </span>
              <code className="rounded-xl bg-secondary px-3 py-2 text-sm break-all">
                {backup.path}
              </code>
            </dd>
          ) : (
            <dd className="text-sm text-muted-foreground">{t("admin.about.noBackup")}</dd>
          )}
        </div>
      </dl>
    </section>
  );
}

/** Which accounts members can connect, and the Google and Microsoft OAuth clients. */
function ConnectedServicesPanel() {
  const { t } = useTranslation();
  const data = useConnectionSettings().data;
  return (
    <section className="panel grid max-w-3xl gap-6 p-(--panel-pad)">
      <div className="grid gap-1">
        <h2 className="text-lg font-medium">{t("connections.admin.title")}</h2>
        <p className="text-sm text-muted-foreground">{t("connections.admin.hint")}</p>
      </div>
      {data ? (
        <>
          <div className="grid gap-2">
            <Label>{t("connections.admin.redirect")}</Label>
            <code
              className="rounded-xl bg-secondary px-3 py-2 text-sm break-all"
              data-testid="redirect-uri"
            >
              {data.redirect_uri}
            </code>
          </div>
          <ul className="grid gap-2" aria-label={t("connections.admin.providers")}>
            {data.providers.map((p) => (
              <ProviderToggle key={p.id} provider={p} />
            ))}
          </ul>
          {data.providers
            .filter((p) => p.auth === "oauth")
            .map((p) => (
              <OAuthClientForm key={p.id} provider={p} />
            ))}
        </>
      ) : (
        <Loading />
      )}
    </section>
  );
}

/** A provider: offered or not, and for which services. */
function ProviderToggle({ provider: p }: { provider: ProviderSetting }) {
  const { t } = useTranslation();
  const set = useSetConnectionProvider();
  const save = (enabled: boolean, services: ProviderSetting["services"]) =>
    set.mutate(
      { provider: p.id, body: { enabled, services } },
      { onError: (err) => toast.error(errorMessage(err, t)) },
    );
  return (
    <li className="grid gap-2 rounded-2xl border p-3" data-testid={`provider-${p.id}`}>
      <div className="flex items-center gap-3">
        <div className="grid min-w-0 flex-1">
          <span className="font-medium">{p.name}</span>
          <span className="text-sm text-muted-foreground">
            {t(`connections.admin.auth_${p.auth}`)}
          </span>
        </div>
        <Switch
          checked={p.enabled}
          aria-label={`${t("connections.admin.enabled")}: ${p.name}`}
          disabled={set.isPending}
          onCheckedChange={(v) =>
            save(v, p.enabled_services.length ? p.enabled_services : p.services)
          }
        />
      </div>
      {p.enabled && p.services.length > 1 && (
        <div className="flex flex-wrap gap-4">
          {p.services.map((s) => {
            const on = p.enabled_services.includes(s);
            return (
              <Label variant="choice" key={s} className="flex items-center gap-2 font-normal">
                <Checkbox
                  checked={on}
                  disabled={set.isPending || (on && p.enabled_services.length === 1)}
                  onCheckedChange={(c) =>
                    save(
                      true,
                      p.services.filter((x) => (x === s ? !!c : p.enabled_services.includes(x))),
                    )
                  }
                />
                {t(`connections.service_${s}`)}
              </Label>
            );
          })}
        </div>
      )}
    </li>
  );
}

function OAuthClientForm({ provider: p }: { provider: ProviderSetting }) {
  const { t } = useTranslation();
  const set = useSetOAuthClient();
  const remove = useRemoveOAuthClient();
  const current = p.client;
  const [form, setForm] = useState({ client_id: "", client_secret: "", tenant: "" });
  const save = (e: FormEvent) => {
    e.preventDefault();
    set.mutate(
      { provider: p.id, body: { ...form, tenant: form.tenant || null } },
      {
        onSuccess: () => {
          setForm({ client_id: "", client_secret: "", tenant: "" });
          toast.success(t("admin.saved"));
        },
        onError: (err) => toast.error(errorMessage(err, t)),
      },
    );
  };
  const input = (k: keyof typeof form, label: string, type = "text") => (
    <div className="grid gap-1.5">
      <Label htmlFor={`${p.id}-${k}`}>{label}</Label>
      <Input
        id={`${p.id}-${k}`}
        type={type}
        value={form[k]}
        autoComplete="off"
        spellCheck={false}
        onChange={(e) => setForm({ ...form, [k]: e.target.value })}
        className="h-11 rounded-xl"
      />
    </div>
  );
  return (
    <form className="grid gap-4 border-t pt-6" onSubmit={save} aria-label={p.name}>
      <div className="flex flex-wrap items-center gap-3">
        <h3 className="flex-1 font-medium">{p.name}</h3>
        <Badge variant={current || p.client_from_env ? "default" : "secondary"}>
          {current
            ? t("connections.admin.configured", { id: current.client_id })
            : p.client_from_env
              ? t("connections.admin.fromEnv")
              : t("connections.admin.notConfigured")}
        </Badge>
      </div>
      <p className="text-sm text-muted-foreground">{t(`connections.admin.${p.id}Help`)}</p>
      <div className="grid gap-4 sm:grid-cols-2">
        {input("client_id", t("connections.admin.clientId"))}
        {input("client_secret", t("connections.admin.clientSecret"), "password")}
        {p.id === "microsoft" && (
          <div className="grid gap-1.5 sm:col-span-2">
            {input("tenant", t("connections.admin.tenant"))}
            <p className="text-sm text-muted-foreground">{t("connections.admin.tenantHint")}</p>
          </div>
        )}
      </div>
      <div className="flex gap-2">
        <Button
          type="submit"
          className="h-(--control-sm) rounded-full px-5"
          disabled={set.isPending || !form.client_id.trim() || !form.client_secret.trim()}
        >
          {set.isPending && <Loader2 className="animate-spin" />}
          {t("connections.save")}
        </Button>
        {current && (
          <Button
            type="button"
            variant="ghost"
            className="h-(--control-sm) rounded-full text-destructive hover:text-destructive"
            disabled={remove.isPending}
            onClick={() => remove.mutate(p.id)}
          >
            {t("connections.admin.remove")}
          </Button>
        )}
      </div>
    </form>
  );
}
