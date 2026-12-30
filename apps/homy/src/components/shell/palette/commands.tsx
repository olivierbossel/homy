import {
  type AppId,
  type Findable,
  settingsSections,
  useCurrentHousehold,
  useIsGuest,
  useLogout,
  useMe,
  useSpaceSelection,
  useSwitchHousehold,
} from "@homy/core";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import {
  Activity,
  House,
  Keyboard,
  Layers,
  LogOut,
  type LucideIcon,
  MessageSquareWarning,
  ServerCog,
  Settings,
  Share2,
  Zap,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { useApps, useCoreModules } from "@/apps";
import { reportProblem } from "@/components/report-problem";
import { useSpaceName } from "@/components/spaces";
import { useExternalModules } from "@/external";
import { errorMessage } from "@/lib/errors";
import { pageActions } from "@/lib/page-actions";
import { CORE, sectionApp, useSettingsContext } from "@/routes/settings-sections";
import { showShortcuts } from "../keyboard";

/** Something the palette does: an action, or a place it goes to. */
export interface Command extends Findable {
  icon: LucideIcon;
  run: () => void;
  /** Shown before the member types: what the page does, the places, what can be added. */
  start?: "page" | "place" | "create";
  /** The app it belongs to, to look in one app only. */
  app?: AppId;
  /** Opens this app: Tab looks in it only. */
  opens?: AppId;
  /** Goes to another page, where focus goes too. */
  goes?: boolean;
  checked?: boolean;
}

/** Everything the palette can do for this member, on this page, now. */
export function useCommands(): Command[] {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const path = useRouterState({ select: (s) => s.location.pathname });
  const apps = useApps();
  const core = useCoreModules();
  const external = useExternalModules();
  const guest = useIsGuest();
  const me = useMe().data;
  const household = useCurrentHousehold();
  const settings = useSettingsContext();
  const switchTo = useSwitchHousehold();
  const logout = useLogout();
  const spaceName = useSpaceName();
  const space = useSpaceSelection((e) => toast.error(errorMessage(e, t)));

  const keywords = (id: string) => t(`palette.keywords.${id}`, { defaultValue: "" });
  const go = (to: string, search?: Record<string, string>) => () =>
    void navigate({ to, search: (search ?? {}) as never });

  const here = pageActions();
  const current = apps.find((a) => path === a.path || path.startsWith(`${a.path}/`))?.id;
  const page: Command[] = here.map((a) => ({
    id: `page:${path}:${a.label}`,
    label: a.label,
    hint: t("palette.onThisPage"),
    icon: a.icon ?? Zap,
    run: () => a.onSelect?.(),
    start: "page",
    app: current,
    checked: a.checked,
  }));

  const places: Command[] = [
    ...[...core, ...external].map((m) => ({
      id: `go:${m.path}`,
      label: t(`nav.${m.id}`),
      keywords: keywords(m.id),
      icon: m.icon,
      run: go(m.path),
      start: "place" as const,
      goes: true,
    })),
    ...apps.flatMap((a) => [
      {
        id: `go:${a.path}`,
        label: t(`nav.${a.id}`),
        keywords: keywords(a.id),
        icon: a.icon,
        run: go(a.path),
        start: "place" as const,
        app: a.id,
        opens: a.id,
        goes: true,
      },
      ...(a.sections ?? []).map((s) => ({
        id: `go:${a.path}/${s}`,
        label: t(`${a.sectionLabels ?? ""}${s}`),
        hint: t(`nav.${a.id}`),
        icon: a.icon,
        run: go(`${a.path}/${s}`),
        app: a.id,
        goes: true,
      })),
    ]),
    ...(guest
      ? []
      : [{ id: "go:/jobs", label: t("jobs.title"), icon: Activity, run: go("/jobs"), goes: true }]),
    {
      id: "go:/shared",
      label: t("shared.title"),
      keywords: keywords("shared"),
      icon: Share2,
      run: go("/shared"),
      goes: true,
    },
  ];

  const manager = household?.role === "owner" || household?.role === "admin";
  const create: Command[] = apps.flatMap((a) =>
    (a.create ?? [])
      .filter((c) => !c.managers || manager)
      // The page on screen offers it already.
      .filter(
        (c) =>
          path !== (c.path ?? a.path) || !here.some((x) => x.label === t(c.pageLabel ?? c.label)),
      )
      .map((c) => ({
        id: `new:${c.path ?? a.path}:${c.open}`,
        label: t(c.label),
        hint: t(`nav.${a.id}`),
        icon: c.icon,
        run: go(c.path ?? a.path, { open: c.open }),
        start: "create" as const,
        app: a.id,
      })),
  );

  const sections = (["you", "household"] as const).flatMap((group) => {
    const root = group === "you" ? "/settings" : "/household";
    const title = t(group === "you" ? "nav.settings" : "nav.householdSettings");
    return [
      {
        id: `go:${root}`,
        label: title,
        icon: group === "you" ? Settings : House,
        run: go(root),
        goes: true,
      },
      ...settingsSections(group, settings).map((s) => {
        const app = sectionApp(s);
        return {
          id: `go:${root}/${s}`,
          label: app ? t(`nav.${s}`) : t(CORE[group][s]?.label ?? s),
          hint: title,
          keywords: app ? undefined : keywords(`settings-${s}`),
          icon: CORE[group][s]?.icon ?? app?.icon ?? Settings,
          run: go(`${root}/${s}`),
          app: app?.id,
          goes: true,
        };
      }),
    ];
  });

  const canPick = space.spaces.length > 1 && !space.unavailable;
  const spaces: Command[] = !canPick
    ? []
    : [
        ...space.spaces.map((s) => ({
          id: `space:${s.id}`,
          label: t("palette.showOnly", { name: spaceName(s) }),
          hint: t("settings.spaces"),
          icon: Layers,
          run: () => space.showOnly(s.id),
          checked: space.selected.length === 1 && space.selected[0]?.id === s.id,
        })),
        {
          id: "space:all",
          label: t("palette.showAll"),
          hint: t("settings.spaces"),
          icon: Layers,
          run: space.selectAll,
          checked: space.selected.length === space.spaces.length,
        },
      ];

  const households: Command[] = (me?.households ?? [])
    .filter((h) => h.id !== household?.id)
    .map((h) => ({
      id: `household:${h.id}`,
      label: t("palette.switchTo", { name: h.name }),
      hint: t("settings.household"),
      icon: House,
      run: () => switchTo(h.id),
    }));

  const more: Command[] = [
    ...(me?.is_admin
      ? [
          {
            id: "go:/admin",
            label: t("admin.entry"),
            icon: ServerCog,
            run: go("/admin"),
            goes: true,
          },
        ]
      : []),
    {
      id: "do:report",
      label: t("report.title"),
      keywords: keywords("report"),
      icon: MessageSquareWarning,
      run: reportProblem,
    },
    { id: "do:shortcuts", label: t("keyboard.title"), icon: Keyboard, run: showShortcuts },
    {
      id: "do:signOut",
      label: t("auth.signOut"),
      keywords: keywords("signOut"),
      icon: LogOut,
      run: () => logout.mutate(),
    },
  ];

  return [...page, ...places, ...create, ...sections, ...spaces, ...households, ...more];
}
