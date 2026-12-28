import {
  DIGEST_EVERY,
  type DigestEvery,
  formatBytes,
  hostOf,
  type Language,
  languages,
  localTimeZone,
  useDigest,
  useDigestPreview,
  usedShare,
  useHomy,
  useMe,
  useMyUsage,
  usePreferences,
  useSendDigest,
  useSession,
  useSetDigest,
  useUpdatePreferences,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { useEffect, useMemo } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { errorMessage } from "@/lib/errors";
import { LANGUAGE_LABELS, saveLanguage } from "@/lib/language";
import { type ThemeMode, useTheme } from "@/lib/theme";
import { cn } from "@/lib/utils";
import { Meter } from "./settings-member";
import { Section } from "./settings-ui";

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

/** Settings → Preferences: language, theme, time zone and where my files go. */
export function PreferencesSettings() {
  const { t, i18n } = useTranslation();
  const { mode, setMode } = useTheme();
  const prefs = usePreferences();
  const update = useUpdatePreferences();
  const tz = prefs?.time_zone ?? localTimeZone();
  const zones = useMemo(() => timeZones(tz), [tz]);
  const save = (body: Parameters<typeof update.mutate>[0]) =>
    update.mutate(body, { onError: (e) => toast.error(errorMessage(e, t)) });

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <Section title={t("account.preferences")} hint={t("account.preferencesHint")}>
        <div className="grid items-start gap-6 sm:grid-cols-2">
          <Field label={t("settings.language")}>
            <Select
              value={i18n.language}
              onValueChange={(v) => {
                void i18n.changeLanguage(v);
                saveLanguage(v as Language);
                save({ language: v });
              }}
            >
              <SelectTrigger aria-label={t("settings.language")} className="h-11 rounded-xl">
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
              <SelectTrigger aria-label={t("settings.theme")} className="h-11 rounded-xl">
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
              <SelectTrigger aria-label={t("account.timeZone")} className="h-11 rounded-xl">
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
              value={prefs?.default_space === "family" ? "family" : "mine"}
              onValueChange={(v) => save({ default_space: v })}
            >
              <SelectTrigger aria-label={t("account.defaultSpace")} className="h-11 rounded-xl">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="mine">{t("spaces.mine")}</SelectItem>
                <SelectItem value="family">{t("spaces.family")}</SelectItem>
              </SelectContent>
            </Select>
            <p className="text-xs text-muted-foreground">{t("account.defaultSpaceHint")}</p>
          </Field>
        </div>
      </Section>
      <ServerSection />
    </div>
  );
}

/** The installed apps: which server they use, and going to another one. */
function ServerSection() {
  const { t } = useTranslation();
  const installed = !!useHomy().setup;
  const server = useSession((s) => (s.serverUrl ? hostOf(s.serverUrl) : null));
  if (!installed) return null;
  return (
    <Section title={t("setup.serverRow")} hint={t("setup.serverRowHint")}>
      <div className="flex flex-wrap items-center justify-between gap-4">
        <p className="min-w-0 truncate font-medium">{server ?? t("remote.connect.viaTunnel")}</p>
        <Button asChild variant="outline" className="h-(--control) rounded-full">
          <Link to="/connect" search={{ step: "find" }}>
            {t("auth.changeServer")}
          </Link>
        </Button>
      </div>
    </Section>
  );
}

const HOURS = [...Array(24).keys()];

/** Weekday names, ISO order (1 = Monday). */
function weekdays(locale: string): string[] {
  return Array.from({ length: 7 }, (_, i) =>
    new Date(2024, 0, 1 + i).toLocaleDateString(locale, { weekday: "long" }),
  );
}

/** Settings → Digest. */
export function DigestSettings() {
  const { t, i18n } = useTranslation();
  const digest = useDigest();
  const preview = useDigestPreview();
  const set = useSetDigest();
  const sendNow = useSendDigest();
  const d = digest.data;
  const days = useMemo(() => weekdays(i18n.language), [i18n.language]);
  if (!d) return null;
  const canUse = d.channels_allowed && d.linked_chats > 0;
  const save = (body: { every: string; hour?: number; weekday?: number }) =>
    set.mutate(body, {
      onSuccess: () => toast.success(t("digest.saved")),
      onError: (e) => toast.error(errorMessage(e, t)),
    });

  return (
    <Section title={t("digest.title")} hint={t("digest.hint")}>
      <div className="grid gap-6">
        {!canUse && (
          <p className="rounded-2xl bg-secondary px-4 py-3 text-sm text-muted-foreground">
            {d.channels_allowed ? t("digest.needsChat") : t("digest.channelsOff")}
          </p>
        )}
        <div className="grid gap-6 sm:grid-cols-3">
          <Field label={t("digest.every")}>
            <Select
              value={d.every}
              disabled={!canUse && d.every === "off"}
              onValueChange={(v) => save({ every: v })}
            >
              <SelectTrigger className="h-11 rounded-xl" aria-label={t("digest.every")}>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {DIGEST_EVERY.map((e: DigestEvery) => (
                  <SelectItem key={e} value={e}>
                    {t(`digest.${e}`)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </Field>
          {d.every !== "off" && (
            <Field label={t("digest.hour")}>
              <Select
                value={String(d.hour)}
                onValueChange={(v) => save({ every: d.every, hour: Number(v) })}
              >
                <SelectTrigger className="h-11 rounded-xl" aria-label={t("digest.hour")}>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent className="max-h-72">
                  {HOURS.map((h) => (
                    <SelectItem key={h} value={String(h)}>
                      {`${String(h).padStart(2, "0")}:00`}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>
          )}
          {d.every === "weekly" && (
            <Field label={t("digest.weekday")}>
              <Select
                value={String(d.weekday)}
                onValueChange={(v) => save({ every: d.every, weekday: Number(v) })}
              >
                <SelectTrigger className="h-11 rounded-xl" aria-label={t("digest.weekday")}>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {days.map((name, i) => (
                    <SelectItem key={name} value={String(i + 1)}>
                      {name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </Field>
          )}
        </div>
        <div className="grid gap-2">
          <Label>{t("digest.preview")}</Label>
          {preview.data?.text ? (
            <DigestText text={preview.data.text} />
          ) : (
            <p className="text-sm text-muted-foreground">
              {preview.isPending ? "…" : t("digest.previewEmpty")}
            </p>
          )}
        </div>
        {canUse && preview.data?.text && (
          <Button
            variant="outline"
            className="h-11 w-fit rounded-full px-5"
            disabled={sendNow.isPending}
            onClick={() =>
              sendNow.mutate(undefined, {
                onSuccess: (r) => toast.success(t("digest.sent", { count: r.sent })),
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            {t("digest.sendNow")}
          </Button>
        )}
      </div>
    </Section>
  );
}

/** The digest as the chat shows it: `**bold**` lines and `- ` lists. */
function DigestText({ text }: { text: string }) {
  const bold = (line: string) =>
    line.split(/(\*\*[^*]+\*\*)/).map((part, i) =>
      part.startsWith("**") && part.endsWith("**") ? (
        // biome-ignore lint/suspicious/noArrayIndexKey: parts of one line never move
        <strong key={i} className="font-medium">
          {part.slice(2, -2)}
        </strong>
      ) : (
        part
      ),
    );
  const lines = text.split("\n");
  return (
    <div
      className="grid gap-1 rounded-2xl bg-secondary px-4 py-3 text-sm"
      data-testid="digest-preview"
    >
      {lines.map((line, i) =>
        line === "" ? (
          // biome-ignore lint/suspicious/noArrayIndexKey: lines of one message never move
          <span key={i} className="h-1.5" />
        ) : line.startsWith("- ") ? (
          // biome-ignore lint/suspicious/noArrayIndexKey: lines of one message never move
          <p key={i} className="pl-3 before:-ml-3 before:mr-1.5 before:content-['·']">
            {bold(line.slice(2))}
          </p>
        ) : (
          // biome-ignore lint/suspicious/noArrayIndexKey: lines of one message never move
          <p key={i} className={cn(i === lines.length - 1 && "text-muted-foreground")}>
            {bold(line)}
          </p>
        ),
      )}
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

/** Settings → Usage: my storage and AI use this month. */
export function UsageSettings() {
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
      <dl className="grid items-start gap-6 sm:grid-cols-2">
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
