import {
  formatBytes,
  formatDate,
  type MailProvider,
  type Schemas,
  useDeleteInstanceHousehold,
  useInstanceAbout,
  useInstanceHouseholds,
  useInstanceSettings,
  useInstanceUsers,
  useMailSignIn,
  useMe,
  useRemoveMailSignIn,
  useSetMailSignIn,
  useSetUserAdmin,
  useUpdateInstanceSettings,
} from "@homy/core";
import { Navigate } from "@tanstack/react-router";
import { Loader2, Trash2 } from "lucide-react";
import { type FormEvent, type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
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
import { ModelsPanel } from "./admin-models";

/** The installation admin area: households, users and settings. Admins only. */
export function AdminPage() {
  const { t } = useTranslation();
  const me = useMe();
  if (me.data && !me.data.is_admin) return <Navigate to="/" />;
  return (
    <div className="grid gap-4">
      <div className="px-2 pt-4 pb-2 lg:pt-10">
        <h1 className="text-4xl font-light tracking-tight">{t("admin.title")}</h1>
        <p className="mt-2 max-w-prose text-sm text-muted-foreground">{t("admin.hint")}</p>
      </div>
      <Tabs defaultValue="households" className="min-w-0 gap-4">
        <TabsList className="h-11 w-fit max-w-full justify-start overflow-x-auto rounded-full bg-secondary p-1 ring-1 ring-border [scrollbar-width:none]">
          {(["households", "users", "models", "settings"] as const).map((k) => (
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
        <TabsContent value="settings" className="grid gap-4">
          <AboutPanel />
          <InstanceSettingsPanel />
          <MailSignInPanel />
        </TabsContent>
      </Tabs>
    </div>
  );
}

function Panel({ children }: { children: ReactNode }) {
  return <section className="panel max-w-5xl overflow-x-auto p-2 sm:p-4">{children}</section>;
}

const th = "px-3 py-2 text-left text-xs font-medium text-muted-foreground whitespace-nowrap";
const td = "px-3 py-3 align-middle";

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
      <section className="panel max-w-3xl p-6 sm:p-8">
        <Loading />
      </section>
    );
  return (
    <section className="panel grid max-w-3xl gap-6 p-6 sm:grid-cols-2 sm:p-8">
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
          <Label htmlFor="private-networks">{t("admin.privateNetworks")}</Label>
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
      <section className="panel max-w-3xl p-6 sm:p-8">
        <Loading />
      </section>
    );
  const backup = about.last_update_backup;
  const behind = about.schema_version < about.latest_schema_version;
  return (
    <section className="panel grid max-w-3xl gap-6 p-6 sm:p-8" data-testid="instance-about">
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

/** Google and Microsoft OAuth clients so members can connect Gmail and Outlook addresses. */
function MailSignInPanel() {
  const { t } = useTranslation();
  const data = useMailSignIn().data;
  return (
    <section className="panel grid max-w-3xl gap-6 p-6 sm:p-8">
      <div className="grid gap-1">
        <h2 className="text-lg font-medium">{t("mailboxes.admin.title")}</h2>
        <p className="text-sm text-muted-foreground">{t("mailboxes.admin.hint")}</p>
      </div>
      {data ? (
        <>
          <div className="grid gap-2">
            <Label>{t("mailboxes.admin.redirect")}</Label>
            <code
              className="rounded-xl bg-secondary px-3 py-2 text-sm break-all"
              data-testid="redirect-uri"
            >
              {data.redirect_uri}
            </code>
          </div>
          {(["google", "microsoft"] as const).map((p) => (
            <MailClientForm
              key={p}
              provider={p}
              current={data.clients.find((c) => c.provider === p)}
            />
          ))}
        </>
      ) : (
        <Loading />
      )}
    </section>
  );
}

function MailClientForm({
  provider,
  current,
}: {
  provider: MailProvider;
  current?: Schemas["OAuthClient"];
}) {
  const { t } = useTranslation();
  const set = useSetMailSignIn();
  const remove = useRemoveMailSignIn();
  const [form, setForm] = useState({ client_id: "", client_secret: "", tenant: "" });
  const save = (e: FormEvent) => {
    e.preventDefault();
    set.mutate(
      { provider, body: { ...form, tenant: form.tenant || null } },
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
      <Label htmlFor={`${provider}-${k}`}>{label}</Label>
      <Input
        id={`${provider}-${k}`}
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
    <form className="grid gap-4 border-t pt-6" onSubmit={save}>
      <div className="flex flex-wrap items-center gap-3">
        <h3 className="flex-1 font-medium">{t(`mailboxes.provider_${provider}`)}</h3>
        <Badge variant={current ? "default" : "secondary"}>
          {current
            ? t("mailboxes.admin.configured", { id: current.client_id })
            : t("mailboxes.admin.notConfigured")}
        </Badge>
      </div>
      <p className="text-sm text-muted-foreground">{t(`mailboxes.admin.${provider}Help`)}</p>
      <div className="grid gap-4 sm:grid-cols-2">
        {input("client_id", t("mailboxes.admin.clientId"))}
        {input("client_secret", t("mailboxes.admin.clientSecret"), "password")}
        {provider === "microsoft" && (
          <div className="grid gap-1.5 sm:col-span-2">
            {input("tenant", t("mailboxes.admin.tenant"))}
            <p className="text-sm text-muted-foreground">{t("mailboxes.admin.tenantHint")}</p>
          </div>
        )}
      </div>
      <div className="flex gap-2">
        <Button
          type="submit"
          className="h-10 rounded-full px-5"
          disabled={set.isPending || !form.client_id.trim() || !form.client_secret.trim()}
        >
          {set.isPending && <Loader2 className="animate-spin" />}
          {t("mailboxes.save")}
        </Button>
        {current && (
          <Button
            type="button"
            variant="ghost"
            className="h-10 rounded-full text-destructive hover:text-destructive"
            disabled={remove.isPending}
            onClick={() => remove.mutate(provider)}
          >
            {t("mailboxes.admin.remove")}
          </Button>
        )}
      </div>
    </form>
  );
}
