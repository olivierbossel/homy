import {
  formatBytes,
  type Language,
  languages,
  localTimeZone,
  usedShare,
  useMe,
  useMyUsage,
  usePreferences,
  useUpdatePreferences,
} from "@homy/core";
import { useEffect, useMemo } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { errorMessage } from "@/lib/errors";
import { saveLanguage } from "@/lib/language";
import { type ThemeMode, useTheme } from "@/lib/theme";
import { Section } from "./settings";
import { Meter } from "./settings-member";

const LANGUAGE_LABELS: Record<Language, string> = { en: "English", fr: "Français" };

function timeZones(current: string): string[] {
  const all =
    typeof Intl.supportedValuesOf === "function" ? Intl.supportedValuesOf("timeZone") : [];
  return all.includes(current) ? all : [current, ...all];
}

/**
 * Apply the preferences saved on the server (language, theme) when they differ from this
 * device's, so they follow the member across devices.
 */
export function PreferencesSync() {
  const prefs = usePreferences();
  const { i18n } = useTranslation();
  const setMode = useTheme((s) => s.setMode);
  const mode = useTheme((s) => s.mode);
  // Only when the server's values change, not when this device changes its own.
  // biome-ignore lint/correctness/useExhaustiveDependencies: deliberately keyed on the saved values
  useEffect(() => {
    const lng = prefs?.language as Language | undefined;
    if (lng && languages.includes(lng) && lng !== i18n.language) {
      void i18n.changeLanguage(lng);
      saveLanguage(lng);
    }
    const theme = prefs?.theme as ThemeMode | undefined;
    if (theme && theme !== mode) setMode(theme);
  }, [prefs?.language, prefs?.theme]);
  return null;
}

/** Settings → My account: my preferences and my usage this month. */
export function AccountSettings() {
  const { t, i18n } = useTranslation();
  const { mode, setMode } = useTheme();
  const prefs = usePreferences();
  const update = useUpdatePreferences();
  const tz = prefs?.time_zone ?? localTimeZone();
  const zones = useMemo(() => timeZones(tz), [tz]);
  const save = (body: Parameters<typeof update.mutate>[0]) =>
    update.mutate(body, { onError: (e) => toast.error(errorMessage(e, t)) });

  return (
    <div className="grid gap-4">
      <Section title={t("account.preferences")} hint={t("account.preferencesHint")}>
        <div className="grid gap-6 sm:grid-cols-2">
          <Field label={t("settings.language")}>
            <Select
              value={i18n.language}
              onValueChange={(v) => {
                void i18n.changeLanguage(v);
                saveLanguage(v as Language);
                save({ language: v });
              }}
            >
              <SelectTrigger className="h-11 rounded-xl">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {languages.map((l) => (
                  <SelectItem key={l} value={l}>
                    {LANGUAGE_LABELS[l]}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </Field>
          <Field label={t("settings.theme")}>
            <Select
              value={mode}
              onValueChange={(v) => {
                setMode(v as ThemeMode);
                save({ theme: v });
              }}
            >
              <SelectTrigger className="h-11 rounded-xl">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="light">{t("settings.themeLight")}</SelectItem>
                <SelectItem value="dark">{t("settings.themeDark")}</SelectItem>
                <SelectItem value="system">{t("settings.themeSystem")}</SelectItem>
              </SelectContent>
            </Select>
          </Field>
          <Field label={t("account.timeZone")}>
            <Select value={tz} onValueChange={(v) => save({ time_zone: v })}>
              <SelectTrigger className="h-11 rounded-xl">
                <SelectValue />
              </SelectTrigger>
              <SelectContent className="max-h-72">
                {zones.map((z) => (
                  <SelectItem key={z} value={z}>
                    {z.replaceAll("_", " ")}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </Field>
          <Field label={t("account.defaultSpace")}>
            <Select
              value={prefs?.default_space === "mine" ? "mine" : "family"}
              onValueChange={(v) => save({ default_space: v })}
            >
              <SelectTrigger className="h-11 rounded-xl">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="family">{t("spaces.family")}</SelectItem>
                <SelectItem value="mine">{t("spaces.mine")}</SelectItem>
              </SelectContent>
            </Select>
            <p className="text-xs text-muted-foreground">{t("account.defaultSpaceHint")}</p>
          </Field>
        </div>
      </Section>
      <MyUsage />
    </div>
  );
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="grid gap-2">
      <Label>{label}</Label>
      {children}
    </div>
  );
}

function MyUsage() {
  const { t, i18n } = useTranslation();
  const u = useMyUsage().data;
  const owner = useMe().data?.role === "owner";
  if (!u) return null;
  const lng = i18n.language;
  const n = (x: number) => new Intl.NumberFormat(lng).format(x);
  const bytes = (used: number, limit: number | null | undefined) =>
    limit != null
      ? t("members.used", { used: formatBytes(used, lng), limit: formatBytes(limit, lng) })
      : t("members.usedNoLimit", { used: formatBytes(used, lng) });
  const count = (used: number, limit: number | null | undefined) =>
    limit != null
      ? t("members.count", { used: n(used), limit: n(limit) })
      : t("members.countNoLimit", { used: n(used) });
  return (
    <Section title={t("account.usage")} hint={owner ? undefined : t("account.usageHint")}>
      <dl className="grid gap-6 sm:grid-cols-2">
        <div>
          <dt className="text-sm font-medium">{t("account.storage")}</dt>
          <dd>
            <Meter
              text={bytes(u.storage_used_bytes, u.storage_quota_bytes)}
              share={usedShare(u.storage_used_bytes, u.storage_quota_bytes)}
            />
          </dd>
        </div>
        <div>
          <dt className="text-sm font-medium">{t("account.familyStorage")}</dt>
          <dd>
            <Meter
              text={bytes(u.family_used_bytes, u.family_quota_bytes)}
              share={usedShare(u.family_used_bytes, u.family_quota_bytes)}
            />
          </dd>
        </div>
        {u.ai_enabled ? (
          <>
            <div>
              <dt className="text-sm font-medium">{t("account.messages")}</dt>
              <dd>
                <Meter
                  text={count(u.messages_used, u.messages_limit)}
                  share={usedShare(u.messages_used, u.messages_limit)}
                />
              </dd>
            </div>
            <div>
              <dt className="text-sm font-medium">{t("account.scans")}</dt>
              <dd>
                <Meter
                  text={count(u.scans_used, u.scans_limit)}
                  share={usedShare(u.scans_used, u.scans_limit)}
                />
              </dd>
            </div>
          </>
        ) : (
          <p className="text-sm text-muted-foreground sm:col-span-2">{t("account.aiOff")}</p>
        )}
      </dl>
    </Section>
  );
}
