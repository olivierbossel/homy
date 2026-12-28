import {
  isManager,
  legacySettingsTab,
  resolveSettingsSection,
  type SettingsGroup,
  settingsSections,
  useCurrentHousehold,
} from "@homy/core";
import { Link, Navigate, Outlet, useParams, useRouterState } from "@tanstack/react-router";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";
import { CORE, sectionApp, useSettingsContext } from "./settings-sections";
import { Section } from "./settings-ui";

const DESKTOP = "(min-width: 1024px)";

/** Where each page lives: my settings, and the household's. */
export const SETTINGS_ROOT: Record<SettingsGroup, "/settings" | "/household"> = {
  you: "/settings",
  household: "/household",
};
const SECTION_PATH = {
  you: "/settings/$section",
  household: "/household/$section",
} as const;

function useIsDesktop() {
  const [desktop, setDesktop] = useState(() => window.matchMedia(DESKTOP).matches);
  useEffect(() => {
    const m = window.matchMedia(DESKTOP);
    const on = () => setDesktop(m.matches);
    m.addEventListener("change", on);
    return () => m.removeEventListener("change", on);
  }, []);
  return desktop;
}

/** Links to a section of my settings or of the household's. */
export function SettingsLink({
  group,
  section,
  ...props
}: {
  group: SettingsGroup;
  section: string;
  className?: string;
  onClick?: () => void;
  children: ReactNode;
}) {
  return <Link to={SECTION_PATH[group]} params={{ section }} {...props} />;
}

/**
 * Settings (only me) and Household settings (everyone in it) are two pages with the same shape:
 * the list of sections beside the open one on a wide screen. On a phone the list comes first and
 * each section opens on its own, with a way back.
 */
export function SettingsLayout({ group }: { group: SettingsGroup }) {
  const { t } = useTranslation();
  const household = useCurrentHousehold();
  const atIndex = useRouterState({
    select: (s) => s.location.pathname.replace(/\/$/, "") === SETTINGS_ROOT[group],
  });
  const title = group === "you" ? t("settings.title") : t("settings.householdTitle");
  const hint =
    group === "you"
      ? t("settings.youHint")
      : t("settings.householdHint", { name: household?.name ?? "" });
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <header className={cn("px-2 pt-4 pb-2 lg:block lg:pt-10", !atIndex && "hidden")}>
        {group === "household" && household && (
          <p className="text-sm font-medium text-muted-foreground">{household.name}</p>
        )}
        <h1 className="text-4xl font-light tracking-tight">{title}</h1>
        <p className="mt-2 text-sm text-muted-foreground">{hint}</p>
      </header>
      <div className="grid gap-6 lg:grid-cols-[17rem_minmax(0,1fr)] lg:items-start lg:gap-8">
        <aside className={cn("lg:block lg:self-stretch", !atIndex && "hidden")}>
          <SettingsNav group={group} label={title} />
        </aside>
        <div className={cn("min-w-0", atIndex && "hidden lg:block")}>
          <Link
            to={SETTINGS_ROOT[group]}
            className="mb-4 flex h-(--control-sm) w-fit items-center gap-1 rounded-full pr-3 pl-1.5 text-sm text-muted-foreground hover:bg-accent hover:text-foreground lg:hidden"
          >
            <ChevronLeft className="size-4" /> {title}
          </Link>
          <Outlet />
        </div>
      </div>
    </div>
  );
}

/**
 * `/settings` and `/household`: a wide screen opens the first section, a phone shows the list.
 * Old `/settings?tab=` links land on their section, on either page.
 */
export function SettingsIndex({ group }: { group: SettingsGroup }) {
  const tab = useRouterState({ select: (s) => (s.location.search as { tab?: string }).tab });
  // The router's location moves as soon as a redirect starts, while this page is still shown:
  // redirect only from the page's own address, so a second redirect doesn't override the first.
  const here = useRouterState({
    select: (s) => s.location.pathname.replace(/\/$/, "") === SETTINGS_ROOT[group],
  });
  const ctx = useSettingsContext();
  const desktop = useIsDesktop();
  const loaded = !!useCurrentHousehold();
  if (!here || !loaded || (!tab && !desktop)) return null;
  const to = tab
    ? legacySettingsTab(tab, ctx)
    : { group, section: settingsSections(group, ctx)[0] ?? "" };
  return <Navigate to={SECTION_PATH[to.group]} params={{ section: to.section }} replace />;
}

function SettingsNav({ group, label }: { group: SettingsGroup; label: string }) {
  const { t } = useTranslation();
  const sections = settingsSections(group, useSettingsContext());
  const core = sections.filter((s) => s in CORE[group]);
  const apps = sections.filter((s) => !(s in CORE[group]));
  return (
    <nav aria-label={label} className="panel side-panel moves-with-bar p-3">
      <ul className="grid gap-0.5">
        {core.map((s) => {
          const def = CORE[group][s];
          if (!def) return null;
          return (
            <NavItem key={s} group={group} section={s} label={t(def.label)}>
              <def.icon className="size-5 text-muted-foreground" strokeWidth={1.75} />
            </NavItem>
          );
        })}
      </ul>
      {apps.length > 0 && (
        <>
          <p className="px-4 pt-5 pb-2 text-xs font-medium text-muted-foreground">
            {t("settings.inApps")}
          </p>
          <ul className="grid gap-0.5">
            {apps.map((s) => {
              const app = sectionApp(s);
              if (!app) return null;
              return (
                <NavItem key={s} group={group} section={s} label={t(`nav.${s}`)}>
                  <span className="tile size-6 rounded-md" style={tileStyle(s)}>
                    <app.icon className="size-3.5" strokeWidth={2} />
                  </span>
                </NavItem>
              );
            })}
          </ul>
        </>
      )}
    </nav>
  );
}

function NavItem({
  group,
  section,
  label,
  children,
}: {
  group: SettingsGroup;
  section: string;
  label: string;
  children: ReactNode;
}) {
  return (
    <li>
      <SettingsLink
        group={group}
        section={section}
        className="flex h-(--control-sm) items-center gap-3 rounded-full px-4 text-sm transition-colors hover:bg-accent data-[status=active]:bg-primary data-[status=active]:text-primary-foreground data-[status=active]:[&_svg]:text-primary-foreground"
      >
        {children}
        <span className="min-w-0 flex-1 truncate">{label}</span>
        <ChevronRight className="size-4 text-muted-foreground lg:hidden" />
      </SettingsLink>
    </li>
  );
}

/** `/settings/<section>` and `/household/<section>`. */
export function SettingsSectionPage({ group }: { group: SettingsGroup }) {
  const { section } = useParams({ strict: false }) as { section: string };
  const ctx = useSettingsContext();
  const household = useCurrentHousehold();
  if (!household) return null;
  const shown = resolveSettingsSection(group, section, ctx);
  if (shown !== section)
    return <Navigate to={SECTION_PATH[group]} params={{ section: shown }} replace />;
  return <SettingsSection group={group} section={section} />;
}

/** What a section shows, on its page or in the drawer over an app. */
export function SettingsSection({ group, section }: { group: SettingsGroup; section: string }) {
  const household = useCurrentHousehold();
  const core = CORE[group][section];
  if (core) return <core.Component />;
  return <AppSection group={group} section={section} manager={isManager(household?.role)} />;
}

/** An app's own settings: my preferences, or the household's, with a link to the other one. */
function AppSection({
  group,
  section,
  manager,
}: {
  group: SettingsGroup;
  section: string;
  manager: boolean;
}) {
  const { t } = useTranslation();
  const app = sectionApp(section);
  const Panel = group === "you" ? app?.preferences : app?.settings;
  if (!app || !Panel) return null;
  const name = t(`nav.${app.id}`);
  const other = group === "you" ? manager && !!app.settings : !!app.preferences;
  return (
    <Section
      title={name}
      hint={group === "you" ? t("settings.appYouHint") : t("settings.appHouseholdHint")}
    >
      <Panel />
      {other && (
        <SettingsLink
          group={group === "you" ? "household" : "you"}
          section={app.id}
          className="mt-6 inline-flex min-h-(--control) items-center text-sm text-primary underline-offset-4 hover:underline"
        >
          {group === "you"
            ? t("settings.appHouseholdLink", { app: name })
            : t("settings.appYouLink", { app: name })}
        </SettingsLink>
      )}
    </Section>
  );
}
