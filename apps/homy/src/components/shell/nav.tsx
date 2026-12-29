import {
  useCurrentHousehold,
  useFreshIssues,
  useIsGuest,
  useLogout,
  useMe,
  useSwitchHousehold,
} from "@homy/core";
import { Link, useRouterState } from "@tanstack/react-router";
import {
  Camera,
  Check,
  ChevronsUpDown,
  HeartHandshake,
  House,
  KeyRound,
  LogOut,
  Menu,
  MessageSquareWarning,
  Plus,
  ServerCog,
  Settings,
  Share2,
  Sparkles,
} from "lucide-react";
import { Fragment, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useApps, useCoreModules, useModules } from "@/apps";
import { CreateHouseholdDialog, JoinHouseholdDialog } from "@/components/household-dialogs";
import { Logo } from "@/components/logo";
import { reportProblem } from "@/components/report-problem";
import { SpaceSelector } from "@/components/spaces";
import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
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
import { cn } from "@/lib/utils";
import { openLink } from "@/platform/open-link";
import { platform } from "@/platform/os";
import { JobsLink, useJobsState } from "./jobs-indicator";
import { navMarkRow, navRow } from "./nav-row";

export function initials(name: string) {
  return name
    .split(/\s+/)
    .map((p) => p[0])
    .join("")
    .slice(0, 2)
    .toUpperCase();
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
  // Keep the current module in view when the list is taller than the window, also when the rows
  // around the list load and leave it less room.
  useEffect(() => {
    const nav = navRef.current;
    if (!nav || active < 0) return;
    const show = () =>
      nav.querySelector("[aria-current=page]")?.scrollIntoView({ block: "nearest" });
    show();
    const resized = new ResizeObserver(show);
    resized.observe(nav);
    return () => resized.disconnect();
  }, [active]);
  return (
    <aside className="sticky top-(--edge-top) hidden h-[calc(100dvh-var(--edge-top)-var(--edge-bottom))] w-68 shrink-0 flex-col lg:flex">
      <div className="px-3 pt-2 pb-6">
        <Logo />
      </div>
      <HouseholdSwitcher />
      <SpaceSelector />
      <nav
        ref={navRef}
        className="relative mt-4 flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto scroll-pb-6 pb-6 [mask-image:linear-gradient(to_bottom,black_calc(100%-1.5rem),transparent)]"
        aria-label="Modules"
      >
        <span
          aria-hidden="true"
          className="nav-pill absolute inset-x-0 top-0 h-(--nav-row) rounded-[0.625rem] bg-sidebar-accent"
          style={{
            transform: `translateY(calc(${Math.max(active, 0)} * (var(--nav-row) + 0.125rem)))`,
            opacity: active < 0 ? 0 : 1,
          }}
        />
        {modules.map((m, i) => (
          <Link
            key={m.id}
            to={m.path}
            className={cn(
              navRow,
              "relative z-10",
              i === active && "font-medium text-foreground hover:bg-transparent",
            )}
            data-active={i === active || undefined}
            aria-current={i === active ? "page" : undefined}
          >
            <m.icon className="size-5" strokeWidth={1.75} />
            {t(`nav.${m.id}`)}
          </Link>
        ))}
      </nav>
      <JobsLink />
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
      className={cn(
        navRow,
        "mb-1 data-[status=active]:bg-sidebar-accent data-[status=active]:font-medium data-[status=active]:text-foreground",
      )}
    >
      <House className="size-5 shrink-0" strokeWidth={1.75} />
      <span className="truncate">{t("nav.householdSettings")}</span>
    </Link>
  );
}

/** Which household the app shows; nothing for a member of only one. */
export function HouseholdSwitcher() {
  const me = useMe().data;
  const current = useCurrentHousehold();
  const switchTo = useSwitchHousehold();
  const { t } = useTranslation();
  // A guest's role is member: say guest instead.
  const roleLabel = (h: { role: string; profile: string }) =>
    h.profile === "guest" ? t("members.guest") : t(`roles.${h.role}`);
  if (!me || !current || me.households.length < 2) return null;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger className={cn(navRow, navMarkRow, "w-full")}>
        <span className="grid size-9 place-items-center rounded-lg bg-sidebar-accent text-xs font-semibold">
          {initials(current.name)}
        </span>
        <span className="min-w-0 flex-1">
          <span className="block truncate font-medium">{current.name}</span>
          <span className="block text-xs text-muted-foreground">{roleLabel(current)}</span>
        </span>
        <ChevronsUpDown className="size-4 text-muted-foreground" />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="w-80 max-w-[calc(100vw-2rem)]">
        {me.households.map((h) => (
          <DropdownMenuItem
            key={h.id}
            onSelect={() => h.id !== current.id && switchTo(h.id)}
            className="py-2.5"
          >
            <span className="grid size-9 shrink-0 place-items-center rounded-lg bg-secondary text-xs font-semibold ring-1 ring-border">
              {initials(h.name)}
            </span>
            <span className="min-w-0 flex-1">
              <span className="block truncate">{h.name}</span>
              <span className="block text-xs text-muted-foreground">{roleLabel(h)}</span>
            </span>
            {h.id === current.id && <Check className="size-4" />}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

const DONATE = "https://homy.space/donate/";

export function UserMenu({ compact = false }: { compact?: boolean }) {
  const me = useMe().data;
  // Problems on the server that need an installation admin.
  const fresh = useFreshIssues(!!me?.is_admin).data;
  const logout = useLogout();
  const { t } = useTranslation();
  const [dialog, setDialog] = useState<"new" | "join" | null>(null);
  if (!me) return null;
  // For adults of the household. The app stores don't allow a link to donations in phone apps.
  const os = platform();
  const donates = (me.policy?.profile ?? "adult") === "adult" && os !== "ios" && os !== "android";
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger
          className={
            compact ? "rounded-full p-1 transition hover:bg-accent" : cn(navRow, navMarkRow)
          }
          aria-label={me.user.name}
        >
          <Avatar className={"size-9"}>
            <AvatarFallback className="bg-sidebar-accent text-xs text-foreground">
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
        <DropdownMenuContent
          align="end"
          side={compact ? "bottom" : "top"}
          className="w-80 max-w-[calc(100vw-2rem)]"
        >
          <DropdownMenuLabel className="flex items-center gap-3 py-2.5">
            <Avatar className="size-11">
              <AvatarFallback className="bg-secondary text-sm text-foreground">
                {initials(me.user.name)}
              </AvatarFallback>
            </Avatar>
            <span className="grid min-w-0">
              <span className="truncate text-sm text-foreground">{me.user.name}</span>
              <span className="truncate font-normal">{me.user.email}</span>
            </span>
          </DropdownMenuLabel>
          <DropdownMenuSeparator />
          <DropdownMenuItem asChild>
            <Link to="/settings">
              <Settings /> {t("nav.settings")}
            </Link>
          </DropdownMenuItem>
          <DropdownMenuItem asChild>
            <Link to="/shared">
              <Share2 /> {t("shared.title")}
            </Link>
          </DropdownMenuItem>
          {me.is_admin && (
            <DropdownMenuItem asChild>
              <Link to="/admin" search={fresh ? { tab: "logs" } : {}}>
                <ServerCog /> {t("admin.entry")}
                {!!fresh && (
                  <Badge variant="destructive" className="ml-auto">
                    <span aria-hidden>{fresh}</span>
                    <span className="sr-only">{t("logs.issues.fresh", { count: fresh })}</span>
                  </Badge>
                )}
              </Link>
            </DropdownMenuItem>
          )}
          <DropdownMenuSeparator />
          {me.can_create_households && (
            <DropdownMenuItem onSelect={() => setDialog("new")}>
              <Plus /> {t("households.new")}
            </DropdownMenuItem>
          )}
          <DropdownMenuItem onSelect={() => setDialog("join")}>
            <KeyRound /> {t("households.join")}
          </DropdownMenuItem>
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={() => reportProblem()}>
            <MessageSquareWarning /> {t("report.title")}
          </DropdownMenuItem>
          {donates && (
            <DropdownMenuItem onSelect={() => void openLink(DONATE)}>
              <HeartHandshake /> {t("nav.donate")}
            </DropdownMenuItem>
          )}
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={() => logout.mutate()}>
            <LogOut /> {t("auth.signOut")}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {dialog === "new" && <CreateHouseholdDialog onClose={() => setDialog(null)} />}
      {dialog === "join" && <JoinHouseholdDialog onClose={() => setDialog(null)} />}
    </>
  );
}

const dockItem =
  "flex h-13 min-w-11 flex-auto flex-col items-center justify-center gap-0.5 rounded-full px-1 text-muted-foreground transition-colors sm:max-w-24";
/** The word under a dock icon: small enough for six on a narrow phone, in every language. */
const dockLabel = "whitespace-nowrap text-[0.6875rem] leading-tight font-medium tracking-tight";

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
        className="grid size-13 shrink-0 place-items-center rounded-full bg-brand text-brand-foreground shadow-sm transition-transform active:scale-95"
        aria-label={t("inbox.scan")}
        onClick={() => ref.current?.click()}
      >
        <Camera className="size-6" strokeWidth={1.75} />
      </button>
    </>
  );
}

/** Mobile: floating dock with the most used modules, Ask, and a sheet with everything else. */
export function Dock() {
  const { t } = useTranslation();
  const ask = useAssistant((s) => s.ask);
  const [more, setMore] = useState(false);
  const failedJobs = useJobsState()?.failed ?? 0;
  const modules = useModules();
  const apps = useApps();
  const core = useCoreModules();
  const guest = useIsGuest();
  // Today, Inbox and one app (one marked for the dock first): few enough for a word under each
  // icon. More has everything.
  const docked: ModuleDef[] = [
    ...core.filter((m) => m.id !== "files"),
    ...[...apps.filter((a) => a.dock), ...apps.filter((a) => !a.dock)].slice(0, 1),
  ];
  // The scan button sits in the middle of the dock, whatever the number of items.
  const scanAt = Math.floor((docked.length + 2) / 2);
  const active = useActiveModule(modules);
  const activeInDock = docked.some((m) => m.id === modules[active]?.id);
  return (
    <nav
      className="panel-floating fixed inset-x-3 bottom-3 z-40 flex justify-around rounded-full p-1.5 pb-[max(0.375rem,env(safe-area-inset-bottom))] lg:hidden"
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
              className: "bg-sidebar-accent text-foreground",
              "aria-current": "page",
            }}
            activeOptions={{ exact: m.path === "/" }}
          >
            <m.icon className="size-5.5 shrink-0" strokeWidth={1.75} />
            <span className={dockLabel}>
              {m.id === "inbox" ? t("nav.inboxShort") : t(`nav.${m.id}`)}
            </span>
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
        <Sparkles className="size-5.5 shrink-0 text-brand" strokeWidth={1.75} />
        <span className={dockLabel}>{t("nav.ask")}</span>
      </button>
      <Sheet open={more} onOpenChange={setMore}>
        <SheetTrigger
          className={`${dockItem} ${active >= 0 && !activeInDock ? "bg-sidebar-accent text-foreground" : ""}`}
          aria-label={
            failedJobs > 0
              ? `${t("nav.more")} · ${t("jobs.failed", { count: failedJobs })}`
              : t("nav.more")
          }
        >
          <span className="relative">
            <Menu className="size-5.5" strokeWidth={1.75} />
            {failedJobs > 0 && (
              <span className="absolute -top-0.5 -right-1 size-2 rounded-full bg-destructive ring-2 ring-background" />
            )}
          </span>
          <span className={dockLabel}>{t("nav.more")}</span>
        </SheetTrigger>
        <SheetContent side="bottom" className="max-h-[85dvh] pb-6">
          <SheetHeader className="pb-4">
            <SheetTitle>{t("nav.more")}</SheetTitle>
          </SheetHeader>
          <div className="grid gap-5 overflow-y-auto px-6">
            <div>
              <HouseholdSwitcher />
              <SpaceSelector />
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
            <div className="grid gap-0.5">
              <JobsLink onClick={() => setMore(false)} />
              <Link to="/household" onClick={() => setMore(false)} className={navRow}>
                <House className="size-5" strokeWidth={1.75} /> {t("nav.householdSettings")}
              </Link>
              <Link to="/settings" onClick={() => setMore(false)} className={navRow}>
                <Settings className="size-5" strokeWidth={1.75} /> {t("nav.settings")}
              </Link>
            </div>
          </div>
        </SheetContent>
      </Sheet>
    </nav>
  );
}
