import { useSession } from "@homy/core";
import {
  createRootRoute,
  createRoute,
  createRouter,
  Navigate,
  Outlet,
} from "@tanstack/react-router";
import { AppShell } from "@/components/shell/app-shell";
import { modules } from "@/lib/modules";
import { ConnectPage } from "@/routes/connect";
import { LoginPage } from "@/routes/login";
import { ModulePlaceholder } from "@/routes/module-placeholder";
import { RegisterPage } from "@/routes/register";
import { SettingsPage } from "@/routes/settings";
import { TodayPage } from "@/routes/today";
import { AccountsPage } from "./routes/accounts";
import { BudgetPage } from "./routes/budget";
import { CalendarPage } from "./routes/calendar";
import { ContactsPage } from "./routes/contacts";
import { DocumentsPage } from "./routes/documents";
import { InboxPage } from "./routes/inbox";
import { InvoicesPage } from "./routes/invoices";
import { ShoppingPage } from "./routes/shopping";
import { SubscriptionsPage } from "./routes/subscriptions";

/** Requires a server and a session; otherwise routes to /connect or /login. */
function Protected() {
  const hydrated = useSession((s) => s.hydrated);
  const server = useSession((s) => s.serverUrl);
  const token = useSession((s) => s.token);
  if (!hydrated) return null;
  if (!server) return <Navigate to="/connect" />;
  if (!token) return <Navigate to="/login" />;
  return <AppShell />;
}

/** Auth pages: bounce to the app when already signed in. */
function Public() {
  const hydrated = useSession((s) => s.hydrated);
  const token = useSession((s) => s.token);
  if (!hydrated) return null;
  if (token) return <Navigate to="/" />;
  return <Outlet />;
}

/** Built module screens; anything else shows the placeholder. */
const pages: Record<string, () => React.JSX.Element> = {
  accounts: AccountsPage,
  budget: BudgetPage,
  calendar: CalendarPage,
  contacts: ContactsPage,
  documents: DocumentsPage,
  inbox: InboxPage,
  invoices: InvoicesPage,
  shopping: ShoppingPage,
  subscriptions: SubscriptionsPage,
};

const root = createRootRoute({ component: Outlet });
const app = createRoute({ getParentRoute: () => root, id: "app", component: Protected });
const pub = createRoute({ getParentRoute: () => root, id: "public", component: Public });

const routeTree = root.addChildren([
  app.addChildren([
    createRoute({ getParentRoute: () => app, path: "/", component: TodayPage }),
    createRoute({ getParentRoute: () => app, path: "/settings", component: SettingsPage }),
    ...modules
      .filter((m) => m.path !== "/")
      .map((m) =>
        createRoute({
          getParentRoute: () => app,
          path: m.path,
          component: pages[m.id] ?? (() => <ModulePlaceholder id={m.id} />),
        }),
      ),
  ]),
  pub.addChildren([
    createRoute({ getParentRoute: () => pub, path: "/connect", component: ConnectPage }),
    createRoute({ getParentRoute: () => pub, path: "/login", component: LoginPage }),
    createRoute({ getParentRoute: () => pub, path: "/register", component: RegisterPage }),
  ]),
]);

export const router = createRouter({ routeTree, defaultPreload: "intent" });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
