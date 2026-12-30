import {
  ApiError,
  useCurrentHousehold,
  useHouseholdSync,
  useIsGuest,
  useMe,
  usePhoneAdapter,
  useSession,
} from "@homy/core";
import {
  createRootRoute,
  createRoute,
  createRouter,
  lazyRouteComponent,
  Navigate,
  Outlet,
  redirect,
  useRouterState,
} from "@tanstack/react-router";
import { allApps } from "@/apps";
import { SharedCalendarsPage } from "@/apps/calendar/visitor";
import { SharedContactsPage } from "@/apps/contacts/visitor";
import { OLD_MONEY_PATHS } from "@/apps/money/sections";
import { SharedTodoPage } from "@/apps/todo/visitor";
import { AccessEnded } from "@/components/access-ended";
import { AppRoute } from "@/components/app-off";
import { CrashScreen } from "@/components/crash-screen";
import { AppShell } from "@/components/shell/app-shell";
import { ExternalPage } from "@/external/page";
import { usePhoneOfferDue } from "@/lib/phone-offer";
import { AdminPage, adminSearch } from "@/routes/admin";
import { AuthorizePage } from "@/routes/authorize";
import { ConnectPage, connectSearch } from "@/routes/connect";
import { FilesPage, filesSearch } from "@/routes/files";
import { InboxPage } from "@/routes/inbox";
import { JobsPage } from "@/routes/jobs";
import { LoginPage } from "@/routes/login";
import { NoHouseholdPage } from "@/routes/no-household";
import { RegisterPage } from "@/routes/register";
import { SettingsIndex, SettingsLayout, SettingsSectionPage } from "@/routes/settings";
import { PreferencesSync } from "@/routes/settings-account";
import { SetupAppsPage } from "@/routes/setup-apps";
import { SetupPhonePage } from "@/routes/setup-phone";
import { SharePage } from "@/routes/share-page";
import { SharedPage } from "@/routes/shared";
import { sharedSearch } from "@/routes/shared/parts";
import { TodayPage } from "@/routes/today";

/** Requires a server and a session; otherwise routes to /connect or /login. */
function Protected() {
  const hydrated = useSession((s) => s.hydrated);
  // Paired by code only, the app reaches the server through its tunnel.
  const server = useSession((s) => s.serverUrl ?? s.remoteTicket);
  const token = useSession((s) => s.token);
  if (!hydrated) return null;
  if (!server) return <Navigate to="/connect" />;
  if (!token) return <Navigate to="/login" />;
  return <Shell />;
}

/** A new household's owner chooses its apps once before anything else. */
function Shell() {
  const me = useMe();
  const household = useCurrentHousehold();
  const chosen = useSession((s) => !!s.householdId);
  // A household I'm no longer in is forgotten, and the server opens another one.
  const { stale } = useHouseholdSync();
  const path = useRouterState({ select: (s) => s.location.pathname });
  const phone = !!usePhoneAdapter();
  const offerPhone = usePhoneOfferDue();
  const guest = useIsGuest();
  if (stale) return null;
  // The first open on a device: `/me` says which household opens. A page shown before that would load
  // everything without one, then again, closing whatever the member opened meanwhile.
  if (!chosen && (me.isPending || (me.data?.current_household_id && !me.isPlaceholderData)))
    return null;
  // A member who can't open the household any more (a guest past their last day).
  if (me.error instanceof ApiError && me.error.status === 403) {
    return <AccessEnded message={me.error.message} />;
  }
  if (me.data && !me.data.current_household_id) {
    // An admin in no household can still run the installation.
    return path === "/admin" && me.data.is_admin ? (
      <main className="mx-auto max-w-5xl p-4 sm:p-8">
        <AdminPage />
      </main>
    ) : (
      <NoHouseholdPage />
    );
  }
  const page =
    household && !household.apps_setup_done && household.role === "owner" ? (
      <SetupAppsPage />
    ) : phone && offerPhone && !guest ? (
      <SetupPhonePage />
    ) : (
      <AppShell />
    );
  return (
    <>
      <PreferencesSync />
      {page}
    </>
  );
}

/** Guests have no Inbox. */
function InboxRoute() {
  return useIsGuest() ? <Navigate to="/" /> : <InboxPage />;
}

/** Nor the Files view. */
function FilesRoute() {
  return useIsGuest() ? <Navigate to="/" /> : <FilesPage />;
}

/** Nor the household's background work. */
function JobsRoute() {
  return useIsGuest() ? <Navigate to="/" /> : <JobsPage />;
}

/** Auth pages: bounce to the app when already signed in. */
function Public() {
  const hydrated = useSession((s) => s.hydrated);
  const token = useSession((s) => s.token);
  if (!hydrated) return null;
  if (token) return <Navigate to="/" />;
  return <Outlet />;
}

const root = createRootRoute({ component: Outlet });
const app = createRoute({ getParentRoute: () => root, id: "app", component: Protected });
const pub = createRoute({ getParentRoute: () => root, id: "public", component: Public });
/** A share link: open to anyone, signed in or not. */
const sharedLink = createRoute({
  getParentRoute: () => root,
  path: "/s/$token",
  // An album inside the shared one.
  validateSearch: (s: Record<string, unknown>): { album?: string } =>
    typeof s.album === "string" ? { album: s.album } : {},
  component: SharePage,
});
/** A link to address books, open to anyone too. */
const sharedContactsLink = createRoute({
  getParentRoute: () => root,
  path: "/c/$token",
  component: SharedContactsPage,
});
const sharedCalendarsLink = createRoute({
  getParentRoute: () => root,
  path: "/k/$token",
  component: SharedCalendarsPage,
});
const sharedTodoLink = createRoute({
  getParentRoute: () => root,
  path: "/t/$token",
  component: SharedTodoPage,
});
const settings = createRoute({
  getParentRoute: () => app,
  path: "/settings",
  component: () => <SettingsLayout group="you" />,
});
const householdSettings = createRoute({
  getParentRoute: () => app,
  path: "/household",
  component: () => <SettingsLayout group="household" />,
});

const routeTree = root.addChildren([
  app.addChildren([
    createRoute({ getParentRoute: () => app, path: "/", component: TodayPage }),
    settings.addChildren([
      createRoute({
        getParentRoute: () => settings,
        path: "/",
        component: () => <SettingsIndex group="you" />,
      }),
      // The links moved to the page of everything the member shares.
      createRoute({
        getParentRoute: () => settings,
        path: "links",
        beforeLoad: () => {
          throw redirect({ to: "/shared", replace: true });
        },
      }),
      createRoute({
        getParentRoute: () => settings,
        path: "$section",
        component: () => <SettingsSectionPage group="you" />,
      }),
    ]),
    householdSettings.addChildren([
      createRoute({
        getParentRoute: () => householdSettings,
        path: "/",
        component: () => <SettingsIndex group="household" />,
      }),
      createRoute({
        getParentRoute: () => householdSettings,
        path: "$section",
        component: () => <SettingsSectionPage group="household" />,
      }),
    ]),
    createRoute({
      getParentRoute: () => app,
      path: "/admin",
      component: AdminPage,
      validateSearch: adminSearch,
    }),
    createRoute({ getParentRoute: () => app, path: "/inbox", component: InboxRoute }),
    createRoute({ getParentRoute: () => app, path: "/jobs", component: JobsRoute }),
    createRoute({
      getParentRoute: () => app,
      path: "/shared",
      component: SharedPage,
      validateSearch: sharedSearch,
    }),
    // Where the page was before it was everyone's.
    createRoute({
      getParentRoute: () => app,
      path: "/household/activity",
      beforeLoad: () => {
        throw redirect({ to: "/jobs" });
      },
    }),
    createRoute({
      getParentRoute: () => app,
      path: "/files",
      component: FilesRoute,
      validateSearch: filesSearch,
    }),
    // App routes always exist; a turned-off app says so instead of its page.
    ...allApps.flatMap((m) =>
      [m.path, ...(m.sections ?? []).map((s) => `${m.path}/${s}`)].map((path) => {
        const page = createRoute({
          getParentRoute: () => app,
          path,
          component: () => <AppRoute id={m.id} />,
        });
        if (!m.items || path !== m.path) return page;
        // The page reads the item by itself, and stays in place from one item to another.
        return page.addChildren([
          createRoute({ getParentRoute: () => page, path: "/" }),
          createRoute({ getParentRoute: () => page, path: "$item" }),
        ]);
      }),
    ),
    // The app's id is in the address: the page says so when the member doesn't have it.
    createRoute({ getParentRoute: () => app, path: "/x/$app", component: ExternalPage }),
    // The four apps Money replaced: old links and bookmarks land in Money.
    ...Object.entries(OLD_MONEY_PATHS).map(([path, to]) =>
      createRoute({
        getParentRoute: () => app,
        path,
        beforeLoad: ({ location }) => {
          throw redirect({ to, search: location.search as never, replace: true });
        },
      }),
    ),
  ]),
  sharedLink,
  sharedContactsLink,
  sharedCalendarsLink,
  sharedTodoLink,
  // Signed in or not: Settings → Change server runs the same steps.
  createRoute({
    getParentRoute: () => root,
    path: "/connect",
    component: ConnectPage,
    validateSearch: connectSearch,
  }),
  // Where AI agents send a member to be allowed.
  createRoute({ getParentRoute: () => root, path: "/authorize", component: AuthorizePage }),
  // Development only, never in a build (src/dev).
  ...(import.meta.env.DEV
    ? [
        createRoute({
          getParentRoute: () => root,
          path: "/dev/side-by-side",
          component: lazyRouteComponent(() => import("@/dev/side-by-side"), "SideBySide"),
        }),
      ]
    : []),
  pub.addChildren([
    createRoute({ getParentRoute: () => pub, path: "/login", component: LoginPage }),
    createRoute({
      getParentRoute: () => pub,
      path: "/register",
      component: RegisterPage,
      validateSearch: (s: Record<string, unknown>): { invite?: string } => ({
        invite: typeof s.invite === "string" ? s.invite : undefined,
      }),
    }),
  ]),
]);

export const router = createRouter({
  routeTree,
  defaultPreload: "intent",
  // In the shell, so that the navigation stays.
  defaultErrorComponent: CrashScreen,
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
