import {
  formatBytes,
  formatDate,
  GB,
  isoDay,
  mcpUrl,
  type Schemas,
  useApiTokens,
  useCreateApiToken,
  useCreateInvite,
  useCurrentHousehold,
  useDeleteHousehold,
  usedShare,
  useEnabledApps,
  useHouseholdQuotas,
  useHouseholdStorage,
  useLeaveHousehold,
  useMe,
  useMembers,
  usePhoneBackupAvailable,
  useRemoveMember,
  useRevokeApiToken,
  useSession,
  useSetHouseholdQuotas,
  useUpdateHousehold,
} from "@homy/core";
import { useRouterState } from "@tanstack/react-router";
import {
  Check,
  ChevronRight,
  Copy,
  KeyRound,
  Loader2,
  LogOut,
  Settings2,
  Trash2,
  UserPlus,
} from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenu } from "@/components/item-menu";
import { initials } from "@/components/shell/nav";
import { Avatar, AvatarFallback } from "@/components/ui/avatar";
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
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { errorMessage } from "@/lib/errors";
import { AccountSettings } from "./settings-account";
import { ActivitySettings } from "./settings-activity";
import { AiSettingsPanel } from "./settings-ai";
import { AppSettings } from "./settings-apps";
import { CategorySettings } from "./settings-categories";
import { ChannelSettings } from "./settings-channels";
import { DeviceSettings } from "./settings-devices";
import { EmailSettings } from "./settings-email";
import { MemberSheet, Meter } from "./settings-member";
import { StorageSettings } from "./settings-storage";

export function SettingsPage() {
  const { t } = useTranslation();
  const tab = useRouterState({ select: (s) => (s.location.search as { tab?: string }).tab });
  const apps = useEnabledApps();
  const role = useCurrentHousehold()?.role;
  const owner = role === "owner";
  const manager = owner || role === "admin";
  // Categories sort transactions and plan the budget.
  const categories = apps.includes("money");
  const devices = usePhoneBackupAvailable();
  return (
    <div className="grid gap-4">
      <h1 className="px-2 pt-4 pb-2 text-4xl font-light tracking-tight lg:pt-10">
        {t("settings.title")}
      </h1>
      <Tabs defaultValue={tab ?? "household"} className="min-w-0 gap-4">
        <TabsList className="h-11 w-fit max-w-full justify-start overflow-x-auto rounded-full bg-secondary p-1 ring-1 ring-border [scrollbar-width:none]">
          {(
            [
              "household",
              "apps",
              "members",
              "channels",
              "email",
              "categories",
              "storage",
              "activity",
              "devices",
              "tokens",
              "ai",
              "account",
            ] as const
          )
            .filter((k) => k !== "categories" || categories)
            .filter((k) => k !== "storage" || owner)
            .filter((k) => k !== "activity" || manager)
            .filter((k) => k !== "devices" || devices)
            .map((k) => (
              <TabsTrigger key={k} value={k} className="shrink-0">
                {t(k === "storage" ? "settings.storageTab" : `settings.${k}`)}
              </TabsTrigger>
            ))}
        </TabsList>
        <TabsContent value="household" className="grid gap-4">
          <HouseholdSettings />
          <DangerZone />
        </TabsContent>
        <TabsContent value="apps">
          <AppSettings />
        </TabsContent>
        <TabsContent value="members">
          <MembersSettings />
        </TabsContent>
        <TabsContent value="channels">
          <ChannelSettings />
        </TabsContent>
        <TabsContent value="email">
          <EmailSettings />
        </TabsContent>
        <TabsContent value="categories">
          <CategorySettings />
        </TabsContent>
        <TabsContent value="storage">
          <StorageSettings />
        </TabsContent>
        <TabsContent value="activity">
          <ActivitySettings />
        </TabsContent>
        <TabsContent value="devices">
          <DeviceSettings />
        </TabsContent>
        <TabsContent value="tokens">
          <TokenSettings />
        </TabsContent>
        <TabsContent value="ai">
          <AiSettingsPanel />
        </TabsContent>
        <TabsContent value="account">
          <AccountSettings />
        </TabsContent>
      </Tabs>
    </div>
  );
}

export function Section({
  title,
  hint,
  children,
}: {
  title: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <section className="panel max-w-3xl p-6 sm:p-8">
      <h2 className="text-lg font-medium">{title}</h2>
      {hint && <p className="mt-1 text-sm text-muted-foreground">{hint}</p>}
      <div className="mt-6">{children}</div>
    </section>
  );
}

function HouseholdSettings() {
  const { t } = useTranslation();
  const household = useCurrentHousehold();
  const update = useUpdateHousehold();
  const [name, setName] = useState("");
  const [currency, setCurrency] = useState("");
  useEffect(() => {
    if (household) {
      setName(household.name);
      setCurrency(household.currency);
    }
  }, [household]);
  const canEdit = household?.role !== "member";

  return (
    <Section title={t("settings.household")}>
      <form
        className="grid gap-5 sm:grid-cols-[1fr_10rem_auto] sm:items-end"
        onSubmit={(e) => {
          e.preventDefault();
          update.mutate(
            { name, currency },
            {
              onSuccess: () => toast.success(t("settings.saved")),
              onError: (err) => toast.error(errorMessage(err, t)),
            },
          );
        }}
      >
        <div className="grid gap-2">
          <Label htmlFor="hname">{t("settings.householdName")}</Label>
          <Input
            id="hname"
            value={name}
            disabled={!canEdit}
            onChange={(e) => setName(e.target.value)}
            className="h-11 rounded-xl"
          />
        </div>
        <div className="grid gap-2">
          <Label htmlFor="currency">{t("settings.currency")}</Label>
          <Input
            id="currency"
            value={currency}
            maxLength={3}
            disabled={!canEdit}
            onChange={(e) => setCurrency(e.target.value.toUpperCase())}
            className="h-11 rounded-xl uppercase"
          />
        </div>
        <Button
          type="submit"
          className="h-11 rounded-full px-6"
          disabled={!canEdit || update.isPending}
        >
          {update.isPending && <Loader2 className="animate-spin" />}
          {t("settings.save")}
        </Button>
      </form>
    </Section>
  );
}

/** Leave the household, or (owner) delete it for everyone. */
function DangerZone() {
  const { t } = useTranslation();
  const household = useCurrentHousehold();
  const me = useMe().data;
  const members = useMembers().data;
  const [dialog, setDialog] = useState<"leave" | "delete" | null>(null);
  if (!household || !me) return null;
  const owner = household.role === "owner";
  const lastOwner = owner && (members ?? []).filter((m) => m.role === "owner").length <= 1;
  return (
    <section
      className="panel max-w-3xl p-6 ring-1 ring-destructive/25 sm:p-8"
      aria-labelledby="danger-zone"
    >
      <h2 id="danger-zone" className="text-lg font-medium">
        {t("households.danger")}
      </h2>
      <div className="mt-4 grid divide-y divide-border">
        <div className="flex flex-col gap-3 py-4 first:pt-0 sm:flex-row sm:items-center sm:justify-between">
          <div className="grid gap-1">
            <h3 className="font-medium">{t("households.leave")}</h3>
            <p className="max-w-prose text-sm text-muted-foreground">
              {lastOwner ? t("households.lastOwner") : t("households.leaveHint")}
            </p>
          </div>
          <Button
            variant="outline"
            className="h-10 shrink-0 rounded-full px-5"
            disabled={lastOwner || !members}
            onClick={() => setDialog("leave")}
          >
            <LogOut /> {t("households.leaveAction")}
          </Button>
        </div>
        {owner && (
          <div className="flex flex-col gap-3 py-4 last:pb-0 sm:flex-row sm:items-center sm:justify-between">
            <div className="grid gap-1">
              <h3 className="font-medium">{t("households.delete")}</h3>
              <p className="max-w-prose text-sm text-muted-foreground">
                {t("households.deleteHint")}
              </p>
            </div>
            <Button
              variant="destructive"
              className="h-10 shrink-0 rounded-full px-5"
              onClick={() => setDialog("delete")}
            >
              <Trash2 /> {t("households.deleteAction")}
            </Button>
          </div>
        )}
      </div>
      {dialog === "leave" && <LeaveDialog name={household.name} onClose={() => setDialog(null)} />}
      {dialog === "delete" && (
        <DeleteDialog name={household.name} onClose={() => setDialog(null)} />
      )}
    </section>
  );
}

function LeaveDialog({ name, onClose }: { name: string; onClose: () => void }) {
  const { t } = useTranslation();
  const leave = useLeaveHousehold();
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("households.leaveConfirm", { name })}</DialogTitle>
          <DialogDescription>{t("households.leaveHint")}</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            {t("households.cancel")}
          </Button>
          <Button
            variant="destructive"
            disabled={leave.isPending}
            onClick={() =>
              // Awaited, not callbacks: the page moves to another household.
              leave.mutateAsync().then(
                () => {
                  toast.success(t("households.left", { name }));
                  onClose();
                },
                (err) => toast.error(errorMessage(err, t)),
              )
            }
          >
            {leave.isPending && <Loader2 className="animate-spin" />}
            {t("households.leaveAction")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function DeleteDialog({ name, onClose }: { name: string; onClose: () => void }) {
  const { t } = useTranslation();
  const remove = useDeleteHousehold();
  const [typed, setTyped] = useState("");
  const matches = typed.trim() === name.trim();
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            if (!matches) return;
            remove.mutateAsync(typed).then(
              () => {
                toast.success(t("households.deleted", { name }));
                onClose();
              },
              (err) => toast.error(errorMessage(err, t)),
            );
          }}
        >
          <DialogHeader>
            <DialogTitle>{t("households.delete")}</DialogTitle>
            <DialogDescription>{t("households.deleteHint")}</DialogDescription>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="delete-confirm">{t("households.deleteConfirm", { name })}</Label>
            <Input
              id="delete-confirm"
              value={typed}
              autoComplete="off"
              onChange={(e) => setTyped(e.target.value)}
              autoFocus
            />
          </div>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              {t("households.cancel")}
            </Button>
            <Button type="submit" variant="destructive" disabled={!matches || remove.isPending}>
              {remove.isPending && <Loader2 className="animate-spin" />}
              {t("households.deleteAction")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export function CopyField({ value }: { value: string }) {
  const { t } = useTranslation();
  const [copied, setCopied] = useState(false);
  return (
    <div className="flex items-center gap-2 rounded-xl bg-secondary p-1.5 pl-4 ring-1 ring-border">
      <code className="min-w-0 flex-1 truncate font-mono text-sm">{value}</code>
      <Button
        type="button"
        size="sm"
        variant="ghost"
        className="rounded-full"
        onClick={async () => {
          await navigator.clipboard.writeText(value);
          setCopied(true);
          setTimeout(() => setCopied(false), 1500);
        }}
      >
        {copied ? <Check /> : <Copy />} {copied ? t("settings.copied") : t("settings.copy")}
      </Button>
    </div>
  );
}

function MembersSettings() {
  const { t, i18n } = useTranslation();
  const me = useMe().data;
  const members = useMembers();
  const remove = useRemoveMember();
  const invite = useCreateInvite();
  const [role, setRole] = useState<Schemas["Role"]>("member");
  const [profile, setProfile] = useState<Schemas["Profile"]>("adult");
  const [lastDay, setLastDay] = useState("");
  const [open, setOpen] = useState<Schemas["Member"] | null>(null);
  const canManage = me?.role !== "member";
  const isOwner = me?.role === "owner";

  return (
    <div className="grid gap-4">
      <Section title={t("settings.members")}>
        <ul className="divide-y divide-border">
          {members.data?.map((m) => {
            const manageable = isOwner && m.role !== "owner";
            const removable = canManage && m.user_id !== me?.user.id;
            return (
              <ItemMenu
                key={m.user_id}
                disabled={!manageable && !removable}
                actions={[
                  manageable && {
                    label: t("members.manage"),
                    icon: Settings2,
                    onSelect: () => setOpen(m),
                  },
                  removable && {
                    label: t("settings.remove"),
                    icon: Trash2,
                    destructive: true,
                    separated: true,
                    onSelect: () =>
                      remove.mutate(m.user_id, { onError: (e) => toast.error(errorMessage(e, t)) }),
                  },
                ]}
              >
                <li className="flex items-center gap-3 py-3">
                  <Avatar className="size-9">
                    <AvatarFallback>{initials(m.name)}</AvatarFallback>
                  </Avatar>
                  <div className="min-w-0 flex-1">
                    <p className="truncate font-medium">{m.name}</p>
                    <p className="truncate text-sm text-muted-foreground">{m.email}</p>
                  </div>
                  {m.profile === "child" && (
                    <Badge variant="outline" className="rounded-full">
                      {t("members.child")}
                    </Badge>
                  )}
                  {m.profile === "guest" && (
                    <Badge variant="outline" className="rounded-full">
                      {!m.access_until
                        ? t("members.guest")
                        : m.access_until < isoDay()
                          ? t("members.guestEnded")
                          : t("members.guestUntil", {
                              date: formatDate(m.access_until, i18n.language),
                            })}
                    </Badge>
                  )}
                  <Badge variant="secondary" className="rounded-full">
                    {t(`roles.${m.role}`)}
                  </Badge>
                  {manageable && (
                    <Button
                      variant="outline"
                      size="sm"
                      className="ml-2 rounded-full"
                      onClick={() => setOpen(m)}
                    >
                      {t("members.manage")} <ChevronRight />
                    </Button>
                  )}
                  {removable && (
                    <Button
                      variant="ghost"
                      size="sm"
                      className="rounded-full text-destructive hover:text-destructive"
                      onClick={() =>
                        remove.mutate(m.user_id, {
                          onError: (e) => toast.error(errorMessage(e, t)),
                        })
                      }
                    >
                      {t("settings.remove")}
                    </Button>
                  )}
                </li>
              </ItemMenu>
            );
          })}
        </ul>
      </Section>
      {isOwner && <QuotaSettings />}
      {canManage && (
        <Section title={t("settings.invite")}>
          <div className="flex flex-wrap items-end gap-3">
            {isOwner && (
              <div className="grid gap-2">
                <Label>{t("settings.inviteAs")}</Label>
                <Select
                  value={profile}
                  onValueChange={(v) => {
                    setProfile(v as Schemas["Profile"]);
                    if (v !== "adult") setRole("member");
                  }}
                >
                  <SelectTrigger
                    className="h-11 w-40 rounded-xl"
                    aria-label={t("settings.inviteAs")}
                  >
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="adult">{t("members.adult")}</SelectItem>
                    <SelectItem value="child">{t("members.child")}</SelectItem>
                    <SelectItem value="guest">{t("members.guest")}</SelectItem>
                  </SelectContent>
                </Select>
              </div>
            )}
            {profile === "guest" && (
              <div className="grid gap-2">
                <Label htmlFor="invite-last-day">{t("settings.inviteLastDay")}</Label>
                <Input
                  id="invite-last-day"
                  type="date"
                  className="h-11 w-44 rounded-xl"
                  min={isoDay()}
                  value={lastDay}
                  onChange={(e) => setLastDay(e.target.value)}
                />
              </div>
            )}
            <div className="grid gap-2">
              <Label>{t("settings.inviteRole")}</Label>
              <Select
                value={role}
                disabled={profile !== "adult"}
                onValueChange={(v) => setRole(v as Schemas["Role"])}
              >
                <SelectTrigger className="h-11 w-40 rounded-xl">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="member">{t("roles.member")}</SelectItem>
                  <SelectItem value="admin">{t("roles.admin")}</SelectItem>
                </SelectContent>
              </Select>
            </div>
            <Button
              className="h-11 rounded-full px-5"
              disabled={invite.isPending}
              onClick={() =>
                invite.mutate(
                  { role, profile, access_until: profile === "guest" && lastDay ? lastDay : null },
                  { onError: (e) => toast.error(errorMessage(e, t)) },
                )
              }
            >
              <UserPlus /> {t("settings.invite")}
            </Button>
          </div>
          {invite.data && (
            <div className="mt-5 grid gap-2">
              <p className="text-sm text-muted-foreground">
                {t("settings.inviteCreated", {
                  date: formatDate(invite.data.expires_at, i18n.language),
                })}
              </p>
              <CopyField value={invite.data.code} />
            </div>
          )}
        </Section>
      )}
      <MemberSheet member={open} onClose={() => setOpen(null)} />
    </div>
  );
}

const QUOTA_CHOICES = [1, 5, 10, 20, 50, 100] as const;

/** Owner: the default quota per member and the Family space quota. */
function QuotaSettings() {
  const { t, i18n } = useTranslation();
  const quotas = useHouseholdQuotas().data;
  const set = useSetHouseholdQuotas();
  if (!quotas) return null;
  const value = (b: number | null | undefined) => (b == null ? "none" : String(b / GB));
  const options = (b: number | null | undefined) =>
    [...new Set([...QUOTA_CHOICES, ...(b != null ? [b / GB] : [])])].sort((a, z) => a - z);
  const field = (key: "default_quota_bytes" | "shared_quota_bytes", label: string) => (
    <div className="grid gap-2">
      <Label>{label}</Label>
      <Select
        value={value(quotas[key])}
        onValueChange={(v) =>
          set.mutate(
            { ...quotas, [key]: v === "none" ? null : Number(v) * GB },
            {
              onSuccess: () => toast.success(t("settings.saved")),
              onError: (e) => toast.error(errorMessage(e, t)),
            },
          )
        }
      >
        <SelectTrigger className="h-11 rounded-xl">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {options(quotas[key]).map((g) => (
            <SelectItem key={g} value={String(g)}>
              {formatBytes(g * GB, i18n.language)}
            </SelectItem>
          ))}
          <SelectItem value="none">{t("members.noLimit")}</SelectItem>
        </SelectContent>
      </Select>
    </div>
  );
  return (
    <Section title={t("members.quotas")} hint={t("members.quotasHint")}>
      <div className="grid gap-6 sm:grid-cols-2">
        {field("default_quota_bytes", t("members.defaultQuota"))}
        {field("shared_quota_bytes", t("members.sharedQuota"))}
      </div>
      <StorageOverview />
    </Section>
  );
}

/** How full each space is: Family first, then each member. Sizes only. */
function StorageOverview() {
  const { t, i18n } = useTranslation();
  const spaces = useHouseholdStorage().data;
  if (!spaces) return null;
  const lng = i18n.language;
  return (
    <div className="mt-8 grid gap-4">
      <div>
        <h3 className="text-sm font-medium">{t("spaces.storage")}</h3>
        <p className="text-xs text-muted-foreground">{t("spaces.storageHint")}</p>
      </div>
      <ul className="grid gap-4 sm:grid-cols-2">
        {spaces.map((s) => (
          <li key={s.user_id ?? "family"}>
            <p className="text-sm">{s.user_id ? s.name : t("account.familyStorage")}</p>
            <Meter
              text={
                s.quota_bytes != null
                  ? t("members.used", {
                      used: formatBytes(s.used_bytes, lng),
                      limit: formatBytes(s.quota_bytes, lng),
                    })
                  : t("members.usedNoLimit", { used: formatBytes(s.used_bytes, lng) })
              }
              share={usedShare(s.used_bytes, s.quota_bytes)}
            />
          </li>
        ))}
      </ul>
    </div>
  );
}

function TokenSettings() {
  const { t, i18n } = useTranslation();
  const tokens = useApiTokens();
  const create = useCreateApiToken();
  const revoke = useRevokeApiToken();
  const [name, setName] = useState("");
  const server = useSession((s) => s.serverUrl) || window.location.origin;

  return (
    <Section title={t("settings.tokens")} hint={t("settings.tokensHint")}>
      <form
        className="flex flex-wrap items-end gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          if (name.trim())
            create.mutate(name, {
              onSuccess: () => setName(""),
              onError: (err) => toast.error(errorMessage(err, t)),
            });
        }}
      >
        <div className="grid flex-1 gap-2">
          <Label htmlFor="tname">{t("settings.tokenName")}</Label>
          <Input
            id="tname"
            placeholder="OpenClaw · Telegram"
            value={name}
            onChange={(e) => setName(e.target.value)}
            className="h-11 rounded-xl"
          />
        </div>
        <Button type="submit" className="h-11 rounded-full px-5" disabled={create.isPending}>
          <KeyRound /> {t("settings.createToken")}
        </Button>
      </form>
      {create.data && (
        <div className="mt-5 grid gap-2">
          <p className="text-sm font-medium text-brand">{t("settings.tokenCreated")}</p>
          <CopyField value={create.data.secret} />
        </div>
      )}
      <div className="mt-6 grid gap-2 rounded-2xl bg-accent/50 p-4">
        <p className="text-sm font-medium">{t("settings.mcp")}</p>
        <CopyField value={mcpUrl(server)} />
        <p className="text-sm text-muted-foreground">{t("settings.mcpHint")}</p>
      </div>
      <ul className="mt-6 divide-y divide-border">
        {tokens.data?.map((tok) => (
          <li key={tok.id} className="flex items-center gap-3 py-3">
            <div className="min-w-0 flex-1">
              <p className="truncate font-medium">{tok.name}</p>
              <p className="text-sm text-muted-foreground">
                <code className="font-mono">{tok.prefix}…</code> ·{" "}
                {tok.last_used_at
                  ? t("settings.lastUsed", { date: formatDate(tok.last_used_at, i18n.language) })
                  : t("settings.neverUsed")}
              </p>
            </div>
            <Button
              variant="outline"
              size="sm"
              className="ml-6 rounded-full text-destructive hover:text-destructive"
              onClick={() => revoke.mutate(tok.id)}
            >
              {t("settings.revoke")}
            </Button>
          </li>
        ))}
      </ul>
    </Section>
  );
}
