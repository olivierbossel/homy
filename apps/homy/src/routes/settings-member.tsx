import {
  type AppId,
  formatBytes,
  GB,
  type MemberPolicy,
  type Schemas,
  usedShare,
  useHouseholdApps,
  useHouseholdQuotas,
  useMemberPolicy,
  useMemberUsage,
  useUpdateMemberPolicy,
} from "@homy/core";
import { cn } from "cn";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { initials } from "@/components/shell/nav";
import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { Switch } from "@/components/ui/switch";
import { UsageBar } from "@/components/usage-bar";
import { errorMessage } from "@/lib/errors";
import { AppList } from "./settings-apps";

/** Choices for a limit; `null` means no limit, `"default"` the household's quota. */
const QUOTA_GB = [1, 5, 20, 50] as const;
const MESSAGES = [50, 200, 500, 1000] as const;
const SCANS = [20, 50, 200] as const;
const GUEST_APPS: AppId[] = ["calendar", "shopping"];

/** Owner only: what one member may use, with their usage this month. */
export function MemberSheet({
  member,
  onClose,
}: {
  member: Schemas["Member"] | null;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  return (
    <Sheet open={!!member} onOpenChange={(open) => !open && onClose()}>
      <SheetContent className="gap-0 overflow-y-auto data-[side=right]:w-full data-[side=right]:sm:max-w-md">
        {member && (
          <>
            <SheetHeader className="flex-row items-center gap-3 border-b border-border p-6">
              <Avatar className="size-11">
                <AvatarFallback>{initials(member.name)}</AvatarFallback>
              </Avatar>
              <div className="min-w-0">
                <SheetTitle className="truncate text-lg font-medium">{member.name}</SheetTitle>
                <SheetDescription className="truncate">{member.email}</SheetDescription>
              </div>
            </SheetHeader>
            <MemberControls userId={member.user_id} />
          </>
        )}
        {!member && <span className="sr-only">{t("members.manage")}</span>}
      </SheetContent>
    </Sheet>
  );
}

function MemberControls({ userId }: { userId: string }) {
  const { t, i18n } = useTranslation();
  const policy = useMemberPolicy(userId);
  const usage = useMemberUsage(userId);
  const quotas = useHouseholdQuotas();
  const householdApps = useHouseholdApps();
  const update = useUpdateMemberPolicy(userId);
  const p = policy.data;
  if (!p) {
    return (
      <div className="grid gap-4 p-6">
        <Skeleton className="h-10 rounded-xl" />
        <Skeleton className="h-40 rounded-xl" />
      </div>
    );
  }
  const save = (body: Schemas["UpdatePolicy"]) =>
    update.mutate(body, { onError: (e) => toast.error(errorMessage(e, t)) });
  const u = usage.data;
  const quota = p.storage_quota_bytes ?? quotas.data?.default_quota_bytes ?? null;
  const lng = i18n.language;
  const child = p.profile === "child";
  const guest = p.profile === "guest";
  // A guest can only ever have Calendar and Shopping.
  const offerable = guest ? householdApps.filter((a) => GUEST_APPS.includes(a)) : householdApps;
  const appsOn = offerable.filter((a) => !p.disabled_apps.includes(a));

  return (
    <div className="grid gap-8 p-6">
      <Block title={t("members.profile")}>
        <div className="grid grid-cols-3 gap-1 rounded-full bg-secondary p-1 ring-1 ring-border">
          {(["adult", "child", "guest"] as const).map((profile) => (
            <button
              key={profile}
              type="button"
              aria-pressed={p.profile === profile}
              onClick={() => p.profile !== profile && save({ profile })}
              className={cn(
                "h-9 rounded-full text-sm font-medium transition-colors focus-visible:outline-2 focus-visible:outline-ring",
                p.profile === profile
                  ? "bg-foreground text-background"
                  : "text-muted-foreground hover:text-foreground",
              )}
            >
              {t(`members.${profile}`)}
            </button>
          ))}
        </div>
        <p className="mt-3 text-sm text-muted-foreground">
          {guest ? t("members.guestHint") : child ? t("members.childHint") : t("members.privacy")}
          {child && <> {t("members.privacyChild")}</>}
        </p>
        {guest && (
          <div className="mt-4 grid gap-2">
            <Label htmlFor="guest-last-day">{t("members.lastDay")}</Label>
            <Input
              id="guest-last-day"
              type="date"
              className="h-11 w-44 rounded-xl"
              defaultValue={p.access_until ?? ""}
              key={p.access_until ?? "none"}
              onBlur={(e) => {
                const v = e.target.value || null;
                if (v !== (p.access_until ?? null)) save({ access_until: v });
              }}
            />
            <p className="text-sm text-muted-foreground">{t("members.lastDayHint")}</p>
          </div>
        )}
        {child && (
          <div className="mt-4">
            <ToggleRow
              id="uploads-approval"
              label={t("members.approval")}
              hint={t("members.approvalHint")}
              checked={p.uploads_need_approval}
              onChange={(uploads_need_approval) => save({ uploads_need_approval })}
            />
          </div>
        )}
      </Block>

      <Block title={t("members.apps")} hint={t("members.appsHint")}>
        <AppList
          value={appsOn}
          only={offerable}
          forMember
          onChange={(next: AppId[]) =>
            save({ disabled_apps: householdApps.filter((a) => !next.includes(a)) })
          }
        />
      </Block>

      {!guest && (
        <Block title={t("members.storage")}>
          <LimitSelect
            label={t("members.quota")}
            value={p.storage_quota_bytes == null ? "default" : String(p.storage_quota_bytes / GB)}
            options={[
              {
                value: "default",
                label: `${t("members.quotaDefault")} · ${
                  quotas.data?.default_quota_bytes != null
                    ? formatBytes(quotas.data.default_quota_bytes, lng)
                    : t("members.noLimit")
                }`,
              },
              ...[
                ...new Set([
                  ...QUOTA_GB,
                  ...(p.storage_quota_bytes != null ? [p.storage_quota_bytes / GB] : []),
                ]),
              ]
                .sort((a, b) => a - b)
                .map((g) => ({ value: String(g), label: formatBytes(g * GB, lng) })),
            ]}
            onChange={(v) => save({ storage_quota_bytes: v === "default" ? null : Number(v) * GB })}
          />
          {u && (
            <Meter
              text={
                quota != null
                  ? t("members.used", {
                      used: formatBytes(u.storage_used_bytes, lng),
                      limit: formatBytes(quota, lng),
                    })
                  : t("members.usedNoLimit", { used: formatBytes(u.storage_used_bytes, lng) })
              }
              share={usedShare(u.storage_used_bytes, quota)}
            />
          )}
        </Block>
      )}

      {guest ? (
        <Block title={t("members.ai")}>
          <ToggleRow
            id="channels"
            label={t("members.channels")}
            hint={t("members.channelsHint")}
            checked={p.channels_allowed}
            onChange={(channels_allowed) => save({ channels_allowed })}
          />
        </Block>
      ) : (
        <Block title={t("members.ai")}>
          <ToggleRow
            id="ai-enabled"
            label={t("members.aiEnabled")}
            hint={t("members.aiEnabledHint")}
            checked={p.ai_enabled}
            onChange={(ai_enabled) => save({ ai_enabled })}
          />
          {p.ai_enabled && (
            <div className="mt-4 grid gap-5">
              <CountLimit
                label={t("members.messages")}
                value={p.ai_monthly_messages}
                choices={MESSAGES}
                used={u?.messages_used}
                onChange={(ai_monthly_messages) => save({ ai_monthly_messages })}
              />
              <CountLimit
                label={t("members.scans")}
                value={p.ai_monthly_scans}
                choices={SCANS}
                used={u?.scans_used}
                onChange={(ai_monthly_scans) => save({ ai_monthly_scans })}
              />
            </div>
          )}
          <div className="mt-4 grid gap-1">
            <ToggleRow
              id="can-write"
              label={t("members.canWrite")}
              hint={t("members.canWriteHint")}
              checked={p.assistant_can_write}
              onChange={(assistant_can_write) => save({ assistant_can_write })}
            />
            <ToggleRow
              id="channels"
              label={t("members.channels")}
              hint={t("members.channelsHint")}
              checked={p.channels_allowed}
              onChange={(channels_allowed) => save({ channels_allowed })}
            />
          </div>
        </Block>
      )}
    </div>
  );
}

function Block({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) {
  return (
    <section>
      <h3 className="font-medium">{title}</h3>
      {hint && <p className="mt-0.5 text-sm text-muted-foreground">{hint}</p>}
      <div className="mt-3">{children}</div>
    </section>
  );
}

export function ToggleRow({
  id,
  label,
  hint,
  checked,
  onChange,
}: {
  id: string;
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <label
      htmlFor={id}
      className="-mx-2 flex cursor-pointer items-center gap-4 rounded-2xl px-2 py-2.5 transition-colors hover:bg-accent/50"
    >
      <span className="min-w-0 flex-1">
        <span className="block text-sm font-medium">{label}</span>
        {hint && <span className="block text-sm text-muted-foreground">{hint}</span>}
      </span>
      <Switch
        id={id}
        className="data-[state=unchecked]:bg-foreground/30!"
        checked={checked}
        onCheckedChange={onChange}
      />
    </label>
  );
}

function LimitSelect({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: { value: string; label: string }[];
  onChange: (v: string) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-4">
      <span className="text-sm">{label}</span>
      <Select value={value} onValueChange={onChange}>
        <SelectTrigger className="h-10 w-auto min-w-36 rounded-xl" aria-label={label}>
          <SelectValue />
        </SelectTrigger>
        <SelectContent align="end">
          {options.map((o) => (
            <SelectItem key={o.value} value={o.value}>
              {o.label}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </div>
  );
}

function CountLimit({
  label,
  value,
  choices,
  used,
  onChange,
}: {
  label: string;
  value: MemberPolicy["ai_monthly_messages"];
  choices: readonly number[];
  used: number | undefined;
  onChange: (v: number | null) => void;
}) {
  const { t, i18n } = useTranslation();
  const n = (x: number) => new Intl.NumberFormat(i18n.language).format(x);
  const options = [...new Set([...choices, ...(value != null ? [value] : [])])].sort(
    (a, b) => a - b,
  );
  return (
    <div>
      <LimitSelect
        label={label}
        value={value == null ? "none" : String(value)}
        options={[
          ...options.map((c) => ({ value: String(c), label: n(c) })),
          { value: "none", label: t("members.noLimit") },
        ]}
        onChange={(v) => onChange(v === "none" ? null : Number(v))}
      />
      {used != null && (
        <Meter
          text={
            value != null
              ? t("members.count", { used: n(used), limit: n(value) })
              : t("members.countNoLimit", { used: n(used) })
          }
          share={usedShare(used, value)}
        />
      )}
    </div>
  );
}

export function Meter({ text, share }: { text: string; share: number | null }) {
  return (
    <div className="mt-2 grid gap-1.5">
      <UsageBar share={share} />
      <p className="text-xs text-muted-foreground tabular-nums">{text}</p>
    </div>
  );
}
