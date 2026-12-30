import {
  APP_REQUIRES,
  type AppId,
  toggleApp,
  useCurrentHousehold,
  useHouseholdApps,
  useSetApps,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { allApps } from "@/apps";
import { Switch } from "@/components/ui/switch";
import { ExternalApps } from "@/external/settings";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { Section } from "./settings-ui";

interface Note {
  app: AppId;
  key: "apps.alsoOff" | "apps.alsoOn" | "apps.keptNote";
  apps?: AppId[];
}

/**
 * The household's apps with a switch each. Dependencies are kept whole (Budget needs Accounts), and
 * the row that changed says what else changed with it.
 */
export function AppList({
  value,
  onChange,
  readOnly = false,
  only,
  forMember = false,
}: {
  value: readonly AppId[];
  onChange: (next: AppId[]) => void;
  readOnly?: boolean;
  /** Show only these apps (a member's list shows the household's apps). */
  only?: readonly AppId[];
  /** A member's list: turning an app off only affects them, so no "off for everyone" note. */
  forMember?: boolean;
}) {
  const { t } = useTranslation();
  const [note, setNote] = useState<Note | null>(null);
  const names = (ids: AppId[]) => ids.map((id) => t(`nav.${id}`)).join(", ");

  const toggle = (id: AppId, on: boolean) => {
    const next = toggleApp(value, id, on);
    const changed = (
      on ? next.filter((a) => !value.includes(a)) : value.filter((a) => !next.includes(a))
    ).filter((a) => a !== id);
    setNote(
      changed.length > 0
        ? { app: id, key: on ? "apps.alsoOn" : "apps.alsoOff", apps: changed }
        : on || forMember
          ? null
          : { app: id, key: "apps.keptNote" },
    );
    onChange(next);
  };

  return (
    <ul className="-mx-2 grid grid-cols-[minmax(0,1fr)]">
      {allApps
        .filter((m) => !only || only.includes(m.id))
        .map((m) => {
          const on = value.includes(m.id);
          const requires = APP_REQUIRES[m.id];
          const label = `app-${m.id}`;
          return (
            <li key={m.id}>
              <label
                htmlFor={label}
                className="flex items-center gap-4 rounded-row px-2 py-3 transition-colors has-[button:not(:disabled)]:cursor-pointer has-[button:not(:disabled)]:hover:bg-accent/50"
              >
                <span
                  className="tile size-10 shrink-0 transition-opacity data-[off]:opacity-45"
                  style={tileStyle(m.id)}
                  data-off={on ? undefined : ""}
                >
                  <m.icon className="size-[1.125rem]" strokeWidth={1.75} />
                </span>
                <span className="min-w-0 flex-1">
                  <span className="block font-medium">{t(`nav.${m.id}`)}</span>
                  <span className="block text-sm text-muted-foreground">
                    {t(`apps.desc.${m.id}`)}
                    {requires && <> · {t("apps.requires", { apps: names(requires) })}</>}
                  </span>
                  {m.settings && on && !forMember && (
                    <Link
                      to="/household/$section"
                      params={{ section: m.id }}
                      className="mt-1 inline-block text-sm text-primary underline-offset-4 hover:underline"
                    >
                      {t("apps.settingsLink", { app: t(`nav.${m.id}`) })}
                    </Link>
                  )}
                  {note?.app === m.id && (
                    <span role="status" className="mt-1 block text-sm text-foreground">
                      {t(note.key, { apps: names(note.apps ?? []), app: t(`nav.${m.id}`) })}
                    </span>
                  )}
                </span>
                <Switch
                  id={label}
                  className="data-[state=unchecked]:bg-foreground/30!"
                  checked={on}
                  disabled={readOnly}
                  onCheckedChange={(checked) => toggle(m.id, checked)}
                />
              </label>
            </li>
          );
        })}
    </ul>
  );
}

/** Settings → Apps: the owner switches apps on and off; everyone else sees what is on. */
export function AppSettings() {
  const { t } = useTranslation();
  const owner = useCurrentHousehold()?.role === "owner";
  const enabled = useHouseholdApps();
  const save = useSetApps();
  // Shown until the household has been refetched, so the switches don't flicker back.
  const [pending, setPending] = useState<AppId[] | null>(null);
  return (
    <div className="grid gap-(--panel-gap,1.5rem)">
      <Section title={t("apps.title")} hint={t("apps.hint")}>
        <AppList
          value={pending ?? enabled}
          readOnly={!owner}
          onChange={(next) => {
            setPending(next);
            save.mutate(next, {
              onError: (err) => toast.error(errorMessage(err, t)),
              onSettled: () => setPending(null),
            });
          }}
        />
        <p className="mt-4 text-sm text-muted-foreground">
          {owner ? t("apps.core") : t("apps.ownerOnly")}
        </p>
      </Section>
      <ExternalApps owner={owner} />
    </div>
  );
}
