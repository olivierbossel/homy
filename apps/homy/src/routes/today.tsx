import {
  daysUntil,
  extractionMoney,
  formatMoney,
  inboxTitle,
  isoDay,
  monthKey,
  useBudget,
  useCalendar,
  useCurrentHousehold,
  useInbox,
  useInvoiceSummary,
  useMe,
  useShoppingLists,
  useSubscriptionSummary,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import {
  ArrowUpRight,
  CalendarDays,
  Inbox,
  PiggyBank,
  Receipt,
  ScanLine,
  ShoppingBasket,
} from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Skeleton } from "@/components/ui/skeleton";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";
import { Meter } from "@/routes/budget";
import { OccurrenceRow } from "@/routes/calendar";
import { dueLabel } from "@/routes/invoices";

function greetingKey(d = new Date()) {
  const h = d.getHours();
  return h < 12 ? "greeting.morning" : h < 18 ? "greeting.afternoon" : "greeting.evening";
}

export function TodayPage() {
  const { t, i18n } = useTranslation();
  const me = useMe();
  const firstName = me.data?.user.name.split(" ")[0] ?? "";
  const counts = useInbox("open").data?.counts;
  const waiting = (counts?.review ?? 0) + (counts?.failed ?? 0);
  const bills = useInvoiceSummary().data;
  const deadlines = (useSubscriptionSummary().data?.deadlines ?? []).filter(
    (s) => s.cancel_by && daysUntil(s.cancel_by) <= 7,
  ).length;
  const urgent = (bills?.overdue ?? 0) + (bills?.due_soon ?? 0) + deadlines;
  const date = new Intl.DateTimeFormat(i18n.language, {
    weekday: "long",
    day: "numeric",
    month: "long",
  }).format(new Date());

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-4">
      <section className="px-2 pt-4 pb-6 lg:pt-10">
        <p className="text-sm text-muted-foreground first-letter:uppercase">{date}</p>
        {me.isPending ? (
          <Skeleton className="mt-2 h-12 w-80 rounded-xl" />
        ) : (
          <h1 className="mt-1 text-4xl font-light tracking-tight text-balance sm:text-5xl">
            {t(greetingKey(), { name: firstName })}
          </h1>
        )}
        <div className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2">
          <p className="text-muted-foreground">
            {urgent > 0
              ? t("today.needsYou", { count: urgent + waiting })
              : waiting > 0
                ? t("today.reviewWaiting", { count: waiting })
                : t("today.allClear")}
          </p>
          <ShoppingPill />
        </div>
      </section>

      <div className="grid grid-cols-[minmax(0,1fr)] gap-4 xl:grid-cols-[1.4fr_1fr] xl:grid-rows-[auto_auto_auto]">
        <Panel id="invoices" icon={<Receipt />} title={t("today.toPay")} to="/invoices" primary>
          <PayList />
        </Panel>
        <Panel id="inbox" icon={<Inbox />} title={t("today.toReview")} to="/inbox">
          <ReviewList />
        </Panel>
        <Panel id="calendar" icon={<CalendarDays />} title={t("today.agenda")} to="/calendar">
          <Agenda />
        </Panel>
        <Panel id="budget" icon={<PiggyBank />} title={t("budget.thisMonth")} to="/budget">
          <BudgetGlance />
        </Panel>
      </div>
    </div>
  );
}

function Panel({
  id,
  icon,
  title,
  to,
  primary = false,
  children,
}: {
  id: string;
  icon: ReactNode;
  title: string;
  to: string;
  primary?: boolean;
  children: ReactNode;
}) {
  return (
    <section className={cn("panel flex flex-col p-5 sm:p-6", primary && "sm:p-8 xl:row-span-3")}>
      <header className={cn("flex items-center gap-3", primary ? "mb-8" : "mb-3")}>
        <span
          className={cn(
            "tile [&_svg]:stroke-[1.75]",
            primary ? "size-12 [&_svg]:size-5" : "size-9 [&_svg]:size-4",
          )}
          style={tileStyle(id)}
        >
          {icon}
        </span>
        <h2 className={cn("flex-1 font-medium", primary ? "text-xl" : "text-base")}>{title}</h2>
        <Link
          to={to}
          aria-label={title}
          className="grid size-9 place-items-center rounded-full text-muted-foreground transition hover:bg-accent hover:text-foreground"
        >
          <ArrowUpRight className="size-4" />
        </Link>
      </header>
      {children}
    </section>
  );
}

function Empty({ text, action }: { text: string; action?: { label: string; to: string } }) {
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-4">
      <p className="max-w-prose text-sm text-muted-foreground">{text}</p>
      {action && (
        <Link
          to={action.to}
          className="inline-flex h-10 w-fit items-center gap-2 rounded-full bg-primary px-5 text-sm font-medium text-primary-foreground transition hover:opacity-90"
        >
          <ScanLine className="size-4" /> {action.label}
        </Link>
      )}
    </div>
  );
}

function PayList() {
  const { t, i18n } = useTranslation();
  const summary = useInvoiceSummary();
  const currency = useCurrentHousehold()?.currency ?? "CHF";
  const s = summary.data;
  if (summary.isLoading) return <Skeleton className="h-32 rounded-2xl" />;
  if (!s || s.open_count === 0)
    return (
      <Empty text={t("today.payEmpty")} action={{ label: t("today.scanBill"), to: "/inbox" }} />
    );
  const [main, ...others] = Object.entries(s.open_total).sort(([a], [b]) =>
    a === currency ? -1 : b === currency ? 1 : a.localeCompare(b),
  );
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-6">
      <div>
        <p className="numeral text-5xl tabular-nums">
          {main && formatMoney(main[1], main[0], i18n.language)}
        </p>
        {others.map(([c, v]) => (
          <p key={c} className="numeral text-lg tabular-nums text-muted-foreground">
            + {formatMoney(v, c, i18n.language)}
          </p>
        ))}
        <p className="mt-2 flex flex-wrap gap-x-3 text-sm text-muted-foreground">
          {s.overdue > 0 && (
            <span className="text-destructive">{t("invoices.overdue", { count: s.overdue })}</span>
          )}
          {s.due_soon > 0 && <span>{t("invoices.dueSoon", { count: s.due_soon })}</span>}
        </p>
      </div>
      <ul className="-mx-2 grid grid-cols-[minmax(0,1fr)]">
        {s.next.map((inv) => {
          const due = dueLabel(inv, t, i18n.language);
          return (
            <li key={inv.id}>
              <Link
                to="/invoices"
                className="flex items-center gap-3 rounded-2xl px-2 py-2.5 transition-colors hover:bg-accent/60"
              >
                <span className="min-w-0 flex-1">
                  <span className="block truncate font-medium">{inv.payee}</span>
                  <span
                    className={cn(
                      "block text-sm",
                      due.tone === "overdue" ? "text-destructive" : "text-muted-foreground",
                    )}
                  >
                    {due.text}
                  </span>
                </span>
                <span className="numeral shrink-0 text-lg tabular-nums">
                  {formatMoney(inv.amount_minor, inv.currency, i18n.language)}
                </span>
              </Link>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function BudgetGlance() {
  const { t, i18n } = useTranslation();
  const b = useBudget(monthKey()).data;
  if (!b) return <Skeleton className="h-10 rounded-2xl" />;
  const money = (v: number) => formatMoney(v, b.currency, i18n.language);
  if (b.spent_minor === 0 && b.planned_minor === 0) return <Empty text={t("budget.empty")} />;
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-2">
      <p className="text-sm">
        {b.planned_minor > 0
          ? t("budget.todayLine", {
              spent: money(b.spent_minor),
              planned: money(b.planned_minor),
            })
          : t("budget.todayNoPlan", { spent: money(b.spent_minor) })}
      </p>
      {b.planned_minor > 0 && (
        <Meter
          value={b.spent_minor}
          max={b.planned_minor}
          pace={b.days_elapsed / b.days_in_month}
        />
      )}
    </div>
  );
}

function ReviewList() {
  const { t, i18n } = useTranslation();
  const inbox = useInbox("open");
  const items = inbox.data?.items ?? [];
  if (inbox.isLoading) return <Skeleton className="h-16 rounded-2xl" />;
  if (!items.length) return <Empty text={t("today.reviewEmpty")} />;
  return (
    <ul className="-mx-2 grid grid-cols-[minmax(0,1fr)]">
      {items.slice(0, 4).map((item) => (
        <li key={item.id}>
          <Link
            to="/inbox"
            className="flex items-center gap-3 rounded-2xl px-2 py-2.5 transition-colors hover:bg-accent/60"
          >
            <span className="min-w-0 flex-1">
              <span className="block truncate text-sm font-medium">{inboxTitle(item)}</span>
              <span className="block truncate text-xs text-muted-foreground">
                {item.status === "processing"
                  ? t("inbox.processing")
                  : item.extraction?.summary || t(`inbox.${item.status}`)}
              </span>
            </span>
            {extractionMoney(item.extraction).amount > 0 && (
              <span className="numeral shrink-0 tabular-nums">
                {formatMoney(
                  Math.round(extractionMoney(item.extraction).amount * 100),
                  extractionMoney(item.extraction).currency,
                  i18n.language,
                )}
              </span>
            )}
          </Link>
        </li>
      ))}
      {items.length > 4 && (
        <li className="px-2 pt-1 text-xs text-muted-foreground">
          {t("inbox.waiting", { count: items.length })}
        </li>
      )}
    </ul>
  );
}

function Agenda() {
  const { t } = useTranslation();
  const today = isoDay();
  const cal = useCalendar(today, today);
  if (cal.isLoading) return <Skeleton className="h-20 rounded-2xl" />;
  const items = cal.data ?? [];
  if (items.length === 0) return <Empty text={t("today.agendaEmpty")} />;
  return (
    <Link
      to="/calendar"
      className="-mx-3 grid grid-cols-[minmax(0,1fr)] gap-0.5 rounded-2xl transition hover:bg-accent/50"
    >
      {items.slice(0, 5).map((o) => (
        <OccurrenceRow key={o.id} o={o} />
      ))}
      {items.length > 5 && (
        <span className="px-3 pb-2 text-sm text-muted-foreground">
          {t("calendar.more", { count: items.length - 5 })}
        </span>
      )}
    </Link>
  );
}

function ShoppingPill() {
  const { t } = useTranslation();
  const lists = useShoppingLists(t("shopping.defaultList")).data ?? [];
  const count = lists.reduce((n, l) => n + l.open_count, 0);
  if (count === 0) return null;
  return (
    <Link
      to="/shopping"
      className="inline-flex h-9 items-center gap-2 rounded-full bg-card px-3.5 text-sm ring-1 ring-border transition hover:bg-accent"
    >
      <ShoppingBasket className="size-4 text-muted-foreground" />
      {t("shopping.toBuy", { count })}
    </Link>
  );
}
