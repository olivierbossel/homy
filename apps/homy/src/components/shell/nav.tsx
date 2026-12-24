import {
  useActivityBadge,
  useCurrentHousehold,
  useIsGuest,
  useLogout,
  useMe,
  useSwitchHousehold,
} from "@homy/core";
import { Link, useRouterState } from "@tanstack/react-router";
import {
  AlertCircle,
  Camera,
  Check,
  ChevronsUpDown,
  House,
  KeyRound,
  LogOut,
  Menu,
  Plus,
  ServerCog,
  Settings,
  Sparkles,
} from "lucide-react";
import { Fragment, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useApps, useCoreModules, useModules } from "@/apps";
import { CreateHouseholdDialog, JoinHouseholdDialog } from "@/components/household-dialogs";
import { Logo } from "@/components/logo";
import { SpaceLens } from "@/components/spaces";
import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Sheet, SheetContent, SheetHeader, SheetTitle, SheetTrigger } from "@/components/ui/sheet";
import { type ModuleDef, tileStyle } from "@/lib/modules";
import { useAssistant } from "@/lib/palette";
import { useSendFiles } from "@/lib/send-files";

export function initials(name: string) {
  return name
    .split(/\s+/)
    .map((p) => p[0])
    .join("")
    .slice(0, 2)
    .toUpperCase();
}

const ITEM_H = 40;
const ITEM_GAP = 2;

const itemClass =
  "relative z-10 flex h-10 shrink-0 items-center gap-3 rounded-full px-3.5 text-[0.9375rem] text-muted-foreground transition-colors duration-200 hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring";

/** Failed background jobs, for the owner and admins; 0 for everyone else. */
function useFailedJobs() {
  const role = useCurrentHousehold()?.role;
  const manager = role === "owner" || role === "admin";
  const failed = useActivityBadge(manager).data ?? 0;
  return manager ? failed : 0;
}

/** A link to Settings → Activity while background jobs have failed. */
function ActivityAlert({ onClick }: { onClick?: () => void }) {
  const { t } = useTranslation();
  const failed = useFailedJobs();
  if (failed === 0) return null;
  return (
    <Link
      to="/household/$section"
      params={{ section: "activity" }}
      onClick={onClick}
      className="mb-2 flex h-10 items-center gap-2.5 rounded-full bg-destructive/10 px-3.5 text-sm text-destructive transition-colors hover:bg-destructive/15 focus-visible:outline-2 focus-visible:outline-ring"
    >
      <AlertCircle className="size-4 shrink-0" />
      <span className="truncate">{t("activity.alert", { count: failed })}</span>
    </Link>
  );
}

/** Index in `modules` of the module matching the current path, or -1. */
function useActiveModule(modules: ModuleDef[]) {
  const path = useRouterState({ select: (s) => s.location.pathname });
  return modules.findIndex((m) => (m.path === "/" ? path === "/" : path.startsWith(m.path)));
}

export function NavPanel() {
  const { t } = useTranslation();
  const modules = useModules();
  const active = useActiveModule(modules);
  const navRef = useRef<HTMLElement>(null);
  // Keep the current module in view when the list is taller than the window.
  useEffect(() => {
    if (active < 0) return;
    navRef.current?.querySelector("[aria-current=page]")?.scrollIntoView({ block: "nearest" });
  }, [active]);
  return (
    <aside className="panel sticky top-4 hidden h-[calc(100dvh-2rem)] w-64 shrink-0 flex-col p-4 lg:flex">
      <div className="px-2 pt-1 pb-5">
        <Logo />
      </div>
      <HouseholdSwitcher />
      <SpaceLens />
      <nav
        ref={navRef}
        className="relative mt-4 flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto scroll-pb-6 pb-6 [mask-image:linear-gradient(to_bottom,black_calc(100%-1.5rem),transparent)]"
        aria-label="Modules"
      >
        <span
          aria-hidden="true"
          className="nav-pill absolute inset-x-0 top-0 h-10 rounded-full bg-primary"
          style={{
            transform: `translateY(${Math.max(active, 0) * (ITEM_H + ITEM_GAP)}px)`,
            opacity: active < 0 ? 0 : 1,
          }}
        />
        {modules.map((m, i) => (
          <Link
            key={m.id}
            to={m.path}
            className={itemClass}
            data-active={i === active || undefined}
            aria-current={i === active ? "page" : undefined}
            style={i === active ? { color: "var(--primary-foreground)" } : undefined}
          >
            <m.icon className="size-[1.125rem]" strokeWidth={1.75} />
            {t(`nav.${m.id}`)}
          </Link>
        ))}
      </nav>
      <ActivityAlert />
      <HouseholdSettingsLink />
      <UserMenu />
    </aside>
  );
}

/** The household's settings, everyone's: at the bottom of the sidebar, above my account. */
function HouseholdSettingsLink() {
  const { t } = useTranslation();
  return (
    <Link
      to="/household"
      className="mb-2 flex h-10 items-center gap-2.5 rounded-full px-3.5 text-sm text-muted-foreground transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring data-[status=active]:bg-accent data-[status=active]:font-medium data-[status=active]:text-foreground"
    >
      <House className="size-4 shrink-0" strokeWidth={1.75} />
      <span className="truncate">{t("nav.householdSettings")}</span>
    </Link>
  );
}

export function HouseholdSwitcher() {
  const me = useMe().data;
  const current = useCurrentHousehold();
  const switchTo = useSwitchHousehold();
  const { t } = useTranslation();
  const [dialog, setDialog] = useState<"new" | "join" | null>(null);
  // A guest's role is member: say guest instead.
  const roleLabel = (h: { role: string; profile: string }) =>
    h.profile === "guest" ? t("members.guest") : t(`roles.${h.role}`);
  if (!me || !current) return <div className="h-12" />;
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger className="flex h-12 w-full items-center gap-3 rounded-2xl bg-secondary px-3 text-left text-sm ring-1 ring-border transition hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring">
          <span className="grid size-7 place-items-center rounded-lg bg-foreground text-xs font-semibold text-background">
            {initials(current.name)}
          </span>
          <span className="min-w-0 flex-1">
            <span className="block truncate font-medium">{current.name}</span>
            <span className="block text-xs text-muted-foreground">{roleLabel(current)}</span>
          </span>
          <ChevronsUpDown className="size-4 text-muted-foreground" />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="w-64">
          {me.households.map((h) => (
            <DropdownMenuItem
              key={h.id}
              onSelect={() => h.id !== current.id && switchTo(h.id)}
              className="gap-3"
            >
              <span className="grid size-7 shrink-0 place-items-center rounded-lg bg-secondary text-xs font-semibold ring-1 ring-border">
                {initials(h.name)}
              </span>
              <span className="min-w-0 flex-1">
                <span className="block truncate">{h.name}</span>
                <span className="block text-xs text-muted-foreground">{roleLabel(h)}</span>
              </span>
              {h.id === current.id && <Check className="size-4" />}
            </DropdownMenuItem>
          ))}
          <DropdownMenuSeparator />
          {me.can_create_households && (
            <DropdownMenuItem onSelect={() => setDialog("new")}>
              <Plus /> {t("households.new")}
            </DropdownMenuItem>
          )}
          <DropdownMenuItem onSelect={() => setDialog("join")}>
            <KeyRound /> {t("households.join")}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {dialog === "new" && <CreateHouseholdDialog onClose={() => setDialog(null)} />}
      {dialog === "join" && <JoinHouseholdDialog onClose={() => setDialog(null)} />}
    </>
  );
}

export function UserMenu({ compact = false }: { compact?: boolean }) {
  const me = useMe().data;
  const logout = useLogout();
  const { t } = useTranslation();
  if (!me) return null;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        className="flex items-center gap-3 rounded-full p-1.5 pr-3 text-left text-sm transition hover:bg-accent focus-visible:outline-2 focus-visible:outline-ring"
        aria-label={me.user.name}
      >
        <Avatar className="size-8">
          <AvatarFallback className="bg-primary text-xs text-primary-foreground">
            {initials(me.user.name)}
          </AvatarFallback>
        </Avatar>
        {!compact && (
          <span className="min-w-0 flex-1">
            <span className="block truncate font-medium">{me.user.name}</span>
            <span className="block truncate text-xs text-muted-foreground">{me.user.email}</span>
          </span>
        )}
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" side={compact ? "bottom" : "top"} className="w-56">
        <DropdownMenuLabel className="truncate">{me.user.email}</DropdownMenuLabel>
        <DropdownMenuSeparator />
        <DropdownMenuItem asChild>
          <Link to="/settings">
            <Settings /> {t("nav.settings")}
          </Link>
        </DropdownMenuItem>
        {me.is_admin && (
          <DropdownMenuItem asChild>
            <Link to="/admin">
              <ServerCog /> {t("admin.entry")}
            </Link>
          </DropdownMenuItem>
        )}
        <DropdownMenuItem onSelect={() => logout.mutate()}>
          <LogOut /> {t("auth.signOut")}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

const dockItem =
  "grid size-11 shrink-0 place-items-center sm:size-12 rounded-full text-muted-foreground transition-colors focus-visible:outline-2 focus-visible:outline-ring";

/** Camera (or photo/PDF picker) straight into the inbox. */
function ScanButton() {
  const { t } = useTranslation();
  const ref = useRef<HTMLInputElement>(null);
  const { sendFiles } = useSendFiles({ linkToInbox: true });
  return (
    <>
      <input
        ref={ref}
        type="file"
        multiple
        accept="image/*,application/pdf"
        capture="environment"
        className="sr-only"
        tabIndex={-1}
        aria-hidden
        onChange={(e) => {
          void sendFiles(e.target.files);
          e.target.value = "";
        }}
      />
      <button
        type="button"
        className="grid size-11 shrink-0 place-items-center rounded-full bg-brand text-brand-foreground shadow-sm transition-transform focus-visible:outline-2 focus-visible:outline-ring active:scale-95 sm:size-12"
        aria-label={t("inbox.scan")}
        onClick={() => ref.current?.click()}
      >
        <Camera className="size-5" strokeWidth={1.75} />
      </button>
    </>
  );
}

/** Mobile: floating dock with the most used modules, Ask, and a sheet with everything else. */
export function Dock() {
  const { t } = useTranslation();
  const ask = useAssistant((s) => s.ask);
  const [more, setMore] = useState(false);
  const failedJobs = useFailedJobs();
  const modules = useModules();
  const apps = useApps();
  const core = useCoreModules();
  const guest = useIsGuest();
  // Today and Inbox, then two apps (the ones marked for the dock first).
  const docked: ModuleDef[] = [
    ...core,
    ...[...apps.filter((a) => a.dock), ...apps.filter((a) => !a.dock)].slice(0, 2),
  ];
  // The scan button sits in the middle of the dock, whatever the number of items.
  const scanAt = Math.floor((docked.length + 2) / 2);
  const active = useActiveModule(modules);
  const activeInDock = docked.some((m) => m.id === modules[active]?.id);
  return (
    <nav
      className="panel fixed inset-x-3 bottom-3 z-40 flex justify-around rounded-full p-1.5 pb-[max(0.375rem,env(safe-area-inset-bottom))] lg:hidden"
      aria-label="Modules"
    >
      {docked.map((m, i) => (
        <Fragment key={m.id}>
          {i === scanAt && !guest && <ScanButton />}
          <Link
            to={m.path}
            aria-label={t(`nav.${m.id}`)}
            className={dockItem}
            activeProps={{
              className: "bg-primary text-primary-foreground",
              "aria-current": "page",
            }}
            activeOptions={{ exact: m.path === "/" }}
          >
            <m.icon className="size-5" strokeWidth={1.75} />
          </Link>
        </Fragment>
      ))}
      {scanAt >= docked.length && !guest && <ScanButton />}
      <button
        type="button"
        className={dockItem}
        aria-label={t("nav.assistant")}
        onClick={() => ask()}
      >
        <Sparkles className="size-5 text-brand" strokeWidth={1.75} />
      </button>
      <Sheet open={more} onOpenChange={setMore}>
        <SheetTrigger
          className={`${dockItem} ${active >= 0 && !activeInDock ? "bg-primary text-primary-foreground" : ""}`}
          aria-label={
            failedJobs > 0
              ? `${t("nav.more")} · ${t("activity.alert", { count: failedJobs })}`
              : t("nav.more")
          }
        >
          <span className="relative">
            <Menu className="size-5" strokeWidth={1.75} />
            {failedJobs > 0 && (
              <span className="absolute -top-0.5 -right-1 size-2 rounded-full bg-destructive ring-2 ring-background" />
            )}
          </span>
        </SheetTrigger>
        <SheetContent
          side="bottom"
          className="max-h-[85dvh] rounded-t-3xl pb-[max(1.5rem,env(safe-area-inset-bottom))]"
        >
          <SheetHeader>
            <SheetTitle>{t("nav.more")}</SheetTitle>
          </SheetHeader>
          <div className="grid gap-4 overflow-y-auto px-4">
            <div>
              <HouseholdSwitcher />
              <SpaceLens />
            </div>
            <div className="grid grid-cols-3 gap-3">
              {modules.map((m) => (
                <Link
                  key={m.id}
                  to={m.path}
                  onClick={() => setMore(false)}
                  className="flex flex-col items-center gap-2 rounded-2xl p-2 text-center text-xs text-muted-foreground transition-colors hover:bg-accent hover:text-foreground"
                  activeProps={{ className: "text-foreground font-medium" }}
                  activeOptions={{ exact: m.path === "/" }}
                >
                  <span className="tile size-12" style={tileStyle(m.id)}>
                    <m.icon className="size-5" strokeWidth={1.75} />
                  </span>
                  {t(`nav.${m.id}`)}
                </Link>
              ))}
            </div>
            <ActivityAlert onClick={() => setMore(false)} />
            <div className="grid grid-cols-2 gap-3">
              <Link
                to="/household"
                onClick={() => setMore(false)}
                className="flex h-11 items-center gap-3 rounded-full px-4 text-sm ring-1 ring-border hover:bg-accent"
              >
                <House className="size-4" /> {t("nav.householdSettings")}
              </Link>
              <Link
                to="/settings"
                onClick={() => setMore(false)}
                className="flex h-11 items-center gap-3 rounded-full px-4 text-sm ring-1 ring-border hover:bg-accent"
              >
                <Settings className="size-4" /> {t("nav.settings")}
              </Link>
            </div>
          </div>
        </SheetContent>
      </Sheet>
    </nav>
  );
}
