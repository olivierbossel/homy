import {
  formatBytes,
  formatDate,
  GB,
  isoDay,
  type Schemas,
  useAppLink,
  useCreateInvite,
  useCurrentHousehold,
  useDeleteHousehold,
  usedShare,
  useHouseholdQuotas,
  useHouseholdStorage,
  useLeaveHousehold,
  useMe,
  useMembers,
  useRemoveMember,
  useSession,
  useSetHouseholdQuotas,
  useUpdateHousehold,
} from "@homy/core";
import { ChevronRight, Copy, Loader2, LogOut, Settings2, Trash2, UserPlus } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenu, ItemMenuButton } from "@/components/item-menu";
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
import { errorMessage } from "@/lib/errors";
import { MemberDialog, Meter } from "./settings-member";
import { FormerSpaces } from "./settings-spaces";
import { CopyField, ReadOnlyNote, Section } from "./settings-ui";

/** Household settings → General: name and currency, then leaving or deleting. */
export function HouseholdGeneral() {
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <HouseholdSettings />
      <DangerZone />
    </div>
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
  if (!household) return null;
  // A plain member reads the household's details; the owner and admins change them.
  if (household.role === "member")
    return (
      <Section title={t("settings.general")}>
        <dl className="grid gap-5 sm:grid-cols-2">
          <div className="grid gap-1">
            <dt className="text-sm text-muted-foreground">{t("settings.householdName")}</dt>
            <dd className="font-medium">{household.name}</dd>
          </div>
          <div className="grid gap-1">
            <dt className="text-sm text-muted-foreground">{t("settings.currency")}</dt>
            <dd className="font-medium">{household.currency}</dd>
          </div>
        </dl>
        <ReadOnlyNote className="mt-6" />
      </Section>
    );

  return (
    <Section title={t("settings.general")}>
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
            onChange={(e) => setCurrency(e.target.value.toUpperCase())}
            className="h-11 rounded-xl uppercase"
          />
        </div>
        <Button type="submit" className="h-11 rounded-full px-6" disabled={update.isPending}>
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
      className="panel max-w-3xl p-(--panel-pad) ring-1 ring-destructive/25 sm:p-8"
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
            variant="destructive"
            className="h-(--control-sm) shrink-0 rounded-full px-5"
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
              className="h-(--control-sm) shrink-0 rounded-full px-5"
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

/** Household settings → Members: who is in, invitations and storage quotas. */
export function MembersSettings() {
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
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <Section title={t("settings.members")}>
        <ul className="divide-y divide-border">
          {members.data?.map((m) => {
            const manageable = isOwner && m.role !== "owner";
            const removable = canManage && m.user_id !== me?.user.id;
            const actions = [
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
            ];
            return (
              <ItemMenu key={m.user_id} disabled={!manageable && !removable} actions={actions}>
                <li className="flex flex-wrap items-center gap-x-4 gap-y-3 py-4">
                  <Avatar className="size-11">
                    <AvatarFallback>{initials(m.name)}</AvatarFallback>
                  </Avatar>
                  <div className="min-w-0 flex-1 basis-40">
                    <p className="truncate font-medium">{m.name}</p>
                    <p className="truncate text-sm text-muted-foreground">{m.email}</p>
                  </div>
                  <div className="flex flex-wrap items-center gap-3 max-sm:w-full">
                    {m.profile === "child" && <Badge variant="outline">{t("members.child")}</Badge>}
                    {m.profile === "guest" && (
                      <Badge variant="outline">
                        {!m.access_until
                          ? t("members.guest")
                          : m.access_until < isoDay()
                            ? t("members.guestEnded")
                            : t("members.guestUntil", {
                                date: formatDate(m.access_until, i18n.language),
                              })}
                      </Badge>
                    )}
                    <Badge variant="secondary">{t(`roles.${m.role}`)}</Badge>
                    {manageable && (
                      <Button
                        variant="outline"
                        size="sm"
                        className="max-sm:ml-auto"
                        onClick={() => setOpen(m)}
                      >
                        {t("members.manage")} <ChevronRight />
                      </Button>
                    )}
                    {removable && (
                      <ItemMenuButton
                        actions={actions}
                        label={t("itemMenu.actions", { name: m.name })}
                        className={manageable ? undefined : "max-sm:ml-auto"}
                      />
                    )}
                  </div>
                </li>
              </ItemMenu>
            );
          })}
        </ul>
      </Section>
      {isOwner && <QuotaSettings />}
      <FormerSpaces />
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
              <InviteLink code={invite.data.code} />
              <p className="mt-3 text-sm text-muted-foreground">{t("channels.inviteHint")}</p>
              <WelcomeMessage code={invite.data.code} />
            </div>
          )}
        </Section>
      )}
      <MemberDialog member={open} onClose={() => setOpen(null)} />
    </div>
  );
}

/** The same invitation as a link that sets the Homy app up. */
function InviteLink({ code }: { code: string }) {
  const { t } = useTranslation();
  const link = useAppLink(code);
  if (!link) return null;
  return (
    <>
      <p className="mt-3 text-sm text-muted-foreground">{t("setup.appLink")}</p>
      <CopyField value={link} />
    </>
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

/** What to send a new member: where to join, and how to chat with Homy afterwards. */
function WelcomeMessage({ code }: { code: string }) {
  const { t } = useTranslation();
  const server = useSession((s) => s.serverUrl) || window.location.origin;
  const text = t("channels.inviteMessage", { url: server.replace(/\/$/, ""), code });
  return (
    <div className="grid gap-2 rounded-2xl bg-secondary p-4 ring-1 ring-border">
      <p className="text-sm whitespace-pre-line">{text}</p>
      <Button
        type="button"
        variant="outline"
        size="sm"
        className="w-fit rounded-full"
        onClick={async () => {
          await navigator.clipboard.writeText(text);
          toast.success(t("settings.copied"));
        }}
      >
        <Copy /> {t("settings.copy")}
      </Button>
    </div>
  );
}
