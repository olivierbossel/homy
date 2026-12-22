import {
  formatDate,
  type Language,
  languages,
  mcpUrl,
  type Schemas,
  useApiTokens,
  useCreateApiToken,
  useCreateInvite,
  useCurrentHousehold,
  useEnabledApps,
  useMe,
  useMembers,
  useRemoveMember,
  useRevokeApiToken,
  useSession,
  useUpdateHousehold,
} from "@homy/core";
import { useRouterState } from "@tanstack/react-router";
import { Check, Copy, KeyRound, Loader2, UserPlus } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { initials } from "@/components/shell/nav";
import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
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
import { saveLanguage } from "@/lib/language";
import { type ThemeMode, useTheme } from "@/lib/theme";
import { AiSettingsPanel } from "./settings-ai";
import { AppSettings } from "./settings-apps";
import { CategorySettings } from "./settings-categories";
import { ChannelSettings } from "./settings-channels";

export function SettingsPage() {
  const { t } = useTranslation();
  const tab = useRouterState({ select: (s) => (s.location.search as { tab?: string }).tab });
  const apps = useEnabledApps();
  // Categories sort transactions and plan the budget.
  const categories = apps.includes("accounts") || apps.includes("budget");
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
              "categories",
              "tokens",
              "ai",
              "preferences",
            ] as const
          )
            .filter((k) => k !== "categories" || categories)
            .map((k) => (
              <TabsTrigger key={k} value={k} className="shrink-0">
                {t(`settings.${k}`)}
              </TabsTrigger>
            ))}
        </TabsList>
        <TabsContent value="household">
          <HouseholdSettings />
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
        <TabsContent value="categories">
          <CategorySettings />
        </TabsContent>
        <TabsContent value="tokens">
          <TokenSettings />
        </TabsContent>
        <TabsContent value="ai">
          <AiSettingsPanel />
        </TabsContent>
        <TabsContent value="preferences">
          <Preferences />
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
  const canManage = me?.role !== "member";

  return (
    <div className="grid gap-4">
      <Section title={t("settings.members")}>
        <ul className="divide-y divide-border">
          {members.data?.map((m) => (
            <li key={m.user_id} className="flex items-center gap-3 py-3">
              <Avatar className="size-9">
                <AvatarFallback>{initials(m.name)}</AvatarFallback>
              </Avatar>
              <div className="min-w-0 flex-1">
                <p className="truncate font-medium">{m.name}</p>
                <p className="truncate text-sm text-muted-foreground">{m.email}</p>
              </div>
              <Badge variant="secondary" className="rounded-full">
                {t(`roles.${m.role}`)}
              </Badge>
              {canManage && m.user_id !== me?.user.id && (
                <Button
                  variant="ghost"
                  size="sm"
                  className="ml-4 rounded-full text-destructive hover:text-destructive"
                  onClick={() =>
                    remove.mutate(m.user_id, { onError: (e) => toast.error(errorMessage(e, t)) })
                  }
                >
                  {t("settings.remove")}
                </Button>
              )}
            </li>
          ))}
        </ul>
      </Section>
      {canManage && (
        <Section title={t("settings.invite")}>
          <div className="flex flex-wrap items-end gap-3">
            <div className="grid gap-2">
              <Label>{t("settings.inviteRole")}</Label>
              <Select value={role} onValueChange={(v) => setRole(v as Schemas["Role"])}>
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
              onClick={() => invite.mutate(role)}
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

function Preferences() {
  const { t, i18n } = useTranslation();
  const { mode, setMode } = useTheme();
  const labels: Record<Language, string> = { en: "English", fr: "Français" };
  return (
    <Section title={t("settings.preferences")}>
      <div className="grid gap-6 sm:grid-cols-2">
        <div className="grid gap-2">
          <Label>{t("settings.language")}</Label>
          <Select
            value={i18n.language}
            onValueChange={(v) => {
              void i18n.changeLanguage(v);
              saveLanguage(v as Language);
            }}
          >
            <SelectTrigger className="h-11 rounded-xl">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {languages.map((l) => (
                <SelectItem key={l} value={l}>
                  {labels[l]}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <div className="grid gap-2">
          <Label>{t("settings.theme")}</Label>
          <Select value={mode} onValueChange={(v) => setMode(v as ThemeMode)}>
            <SelectTrigger className="h-11 rounded-xl">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="light">{t("settings.themeLight")}</SelectItem>
              <SelectItem value="dark">{t("settings.themeDark")}</SelectItem>
              <SelectItem value="system">{t("settings.themeSystem")}</SelectItem>
            </SelectContent>
          </Select>
        </div>
      </div>
    </Section>
  );
}
