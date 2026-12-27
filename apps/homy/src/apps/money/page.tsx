import {
  type Account,
  balanceTotals,
  categoryName,
  formatDate,
  formatMoney,
  inSpace,
  monthKey,
  useAccounts,
  useBudget,
  useCategories,
  useCurrentHousehold,
  useOwnership,
  useSubscriptions,
  useViewSpace,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { ArrowUpRight, Landmark, PiggyBank, Receipt, Repeat } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { ItemMenu } from "@/components/item-menu";
import { FocusChip, SpaceMark, useShareAction } from "@/components/spaces";
import { TodayEmpty } from "@/components/today-panel";
import { Skeleton } from "@/components/ui/skeleton";
import { tileStyle } from "@/lib/modules";
import { AccountsPage } from "./accounts/page";
import { BudgetPage } from "./budget/page";
import { BudgetToday } from "./budget/today";
import { CompaniesPage } from "./companies/page";
import { MoneyHeader, useMoneySection } from "./header";
import { AlertsCard, ForecastCard, ReviewCard } from "./insights";
import { InvoicesPage } from "./invoices/page";
import { InvoicesToday } from "./invoices/today";
import { GoalsPage } from "./planning/goals";
import { SharedPage } from "./planning/shared";
import { TaxesPage } from "./planning/taxes";
import { moneyPath } from "./sections";
import { SubscriptionsPage } from "./subscriptions/page";

/** Money: the overview, or one of its sections, from the URL. */
export function MoneyPage() {
  const section = useMoneySection();
  switch (section) {
    case "accounts":
      return <AccountsPage />;
    case "budget":
      return <BudgetPage />;
    case "bills":
      return <InvoicesPage />;
    case "recurring":
      return <SubscriptionsPage />;
    case "goals":
      return <GoalsPage />;
    case "shared":
      return <SharedPage />;
    case "taxes":
      return <TaxesPage />;
    case "companies":
      return <CompaniesPage />;
    default:
      return <Overview />;
  }
}

function Overview() {
  const { t } = useTranslation();
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <MoneyHeader>
        <FocusChip />
      </MoneyHeader>
      <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter) xl:grid-cols-2">
        <AlertsCard />
        <ForecastCard />
        <Card icon={<Landmark />} tile="accounts" title={t("money.balances")} to="accounts">
          <Balances />
        </Card>
        <Card icon={<Receipt />} tile="invoices" title={t("today.toPay")} to="bills">
          <InvoicesToday />
        </Card>
        <Card icon={<PiggyBank />} tile="budget" title={t("budget.thisMonth")} to="budget">
          <div className="grid gap-5">
            <BudgetToday />
            <TopCategories />
          </div>
        </Card>
        <Card icon={<Repeat />} tile="subscriptions" title={t("money.nextRenewals")} to="recurring">
          <Renewals />
        </Card>
        <ReviewCard />
      </div>
    </div>
  );
}

function Card({
  icon,
  tile,
  title,
  to,
  children,
}: {
  icon: ReactNode;
  tile: string;
  title: string;
  to: "accounts" | "budget" | "bills" | "recurring";
  children: ReactNode;
}) {
  return (
    <section className="panel flex flex-col p-(--panel-pad)">
      <header className="mb-4 flex items-center gap-3">
        <span className="tile size-10 [&_svg]:size-4 [&_svg]:stroke-[1.75]" style={tileStyle(tile)}>
          {icon}
        </span>
        <h2 className="flex-1 font-medium">{title}</h2>
        <Link
          to={moneyPath(to)}
          aria-label={title}
          className="grid size-(--control-sm) place-items-center rounded-full text-muted-foreground transition hover:bg-accent hover:text-foreground"
        >
          <ArrowUpRight className="size-4" />
        </Link>
      </header>
      {children}
    </section>
  );
}

/** The balance an account's statement states, and what moved since. */
export function BalanceLine({ account }: { account: Account }) {
  const { t, i18n } = useTranslation();
  const money = (v: number) => formatMoney(v, account.currency, i18n.language);
  if (account.balance_minor === null || account.balance_minor === undefined)
    return <span className="text-sm text-muted-foreground">{t("accounts.noBalance")}</span>;
  return (
    <span className="grid justify-items-end">
      <span className="numeral text-lg tabular-nums">{money(account.balance_minor)}</span>
      <span className="text-xs text-muted-foreground">
        {account.balance_as_of &&
          t("accounts.asOf", { date: formatDate(account.balance_as_of, i18n.language) })}
        {account.since_balance_count > 0 &&
          ` · ${t("accounts.since", {
            count: account.since_balance_count,
            amount: money(account.since_balance_minor),
          })}`}
      </span>
    </span>
  );
}

function Balances() {
  const { t, i18n } = useTranslation();
  const accounts = useAccounts();
  const currency = useCurrentHousehold()?.currency ?? "CHF";
  const [space] = useViewSpace();
  const ownership = useOwnership();
  const share = useShareAction();
  if (accounts.isLoading) return <Skeleton className="h-24 rounded-2xl" />;
  // The overview is about the space picked in its header.
  const list = inSpace(accounts.data ?? [], space, ownership).filter((a) => !a.archived);
  if (!list.length)
    return (
      <TodayEmpty
        text={t("money.noAccounts")}
        action={{ label: t("accounts.new"), to: moneyPath("accounts") }}
      />
    );
  const { totals } = balanceTotals(list);
  totals.sort(([a], [b]) => (a === currency ? -1 : b === currency ? 1 : a.localeCompare(b)));
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-4">
      {totals.map(([c, v], i) => (
        <p
          key={c}
          className={
            i === 0
              ? "numeral text-4xl tabular-nums"
              : "numeral text-lg tabular-nums text-muted-foreground"
          }
        >
          {i > 0 && "+ "}
          {formatMoney(v, c, i18n.language)}
        </p>
      ))}
      <ul className="-mx-2 grid grid-cols-[minmax(0,1fr)]">
        {list.map((a) => (
          <ItemMenu
            key={a.id}
            actions={[
              share.action({ kind: "account", id: a.id, name: a.name, spaceId: a.space_id }),
              share.space({ kind: "account", id: a.id, name: a.name, spaceId: a.space_id }),
            ]}
          >
            <li>
              <Link
                to={moneyPath("accounts")}
                className="flex items-center gap-3 rounded-2xl px-2 py-2.5 transition-colors hover:bg-accent/60"
              >
                <span className="min-w-0 flex-1">
                  <span className="flex items-center gap-1.5 font-medium">
                    <span className="truncate">{a.name}</span>
                    <SpaceMark still spaceId={a.space_id} />
                  </span>
                  {a.institution && (
                    <span className="block truncate text-sm text-muted-foreground">
                      {a.institution}
                    </span>
                  )}
                </span>
                <BalanceLine account={a} />
              </Link>
            </li>
          </ItemMenu>
        ))}
      </ul>
      {share.dialog}
    </div>
  );
}

/** Where the money went this month: the largest categories. */
function TopCategories() {
  const { t, i18n } = useTranslation();
  const b = useBudget(monthKey()).data;
  const categories = useCategories().data ?? [];
  if (!b) return null;
  const top = b.lines
    .filter((l) => l.spent_minor > 0)
    .sort((x, y) => y.spent_minor - x.spent_minor);
  if (!top.length) return null;
  const max = top[0]?.spent_minor ?? 1;
  return (
    <ul className="grid gap-2.5" aria-label={t("money.whereItWent")}>
      {top.slice(0, 5).map((l) => {
        const c = categories.find((c) => c.id === l.category_id);
        return (
          <li key={l.category_id} className="grid gap-1">
            <span className="flex items-baseline justify-between gap-3 text-sm">
              <span className="truncate">{c ? categoryName(c, t) : "…"}</span>
              <span className="numeral tabular-nums">
                {formatMoney(l.spent_minor, b.currency, i18n.language)}
              </span>
            </span>
            <span className="h-1.5 overflow-hidden rounded-full bg-secondary">
              <span
                className="block h-full rounded-full bg-primary/70"
                style={{ width: `${Math.max(4, (l.spent_minor / max) * 100)}%` }}
              />
            </span>
          </li>
        );
      })}
    </ul>
  );
}

function Renewals() {
  const { t, i18n } = useTranslation();
  const subs = useSubscriptions("active");
  if (subs.isLoading) return <Skeleton className="h-24 rounded-2xl" />;
  const next = (subs.data ?? [])
    .filter((s) => s.next_renewal)
    .sort((a, b) => (a.next_renewal ?? "").localeCompare(b.next_renewal ?? ""))
    .slice(0, 4);
  if (!next.length) return <TodayEmpty text={t("money.noRenewals")} />;
  return (
    <ul className="-mx-2 grid grid-cols-[minmax(0,1fr)]">
      {next.map((s) => (
        <li key={s.id}>
          <Link
            to={moneyPath("recurring")}
            className="flex items-center gap-3 rounded-2xl px-2 py-2.5 transition-colors hover:bg-accent/60"
          >
            <span className="min-w-0 flex-1">
              <span className="block truncate font-medium">{s.name}</span>
              <span className="block text-sm text-muted-foreground">
                {s.next_renewal && formatDate(s.next_renewal, i18n.language)}
              </span>
            </span>
            <span className="numeral shrink-0 text-lg tabular-nums">
              {formatMoney(s.amount_minor, s.currency, i18n.language)}
            </span>
          </Link>
        </li>
      ))}
    </ul>
  );
}
