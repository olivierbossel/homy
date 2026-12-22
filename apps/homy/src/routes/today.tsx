import { extractionMoney, formatMoney, inboxTitle, useInbox, useMe } from "@homy/core";
import { Link } from "@tanstack/react-router";
import { ArrowUpRight, CalendarDays, Inbox, Receipt, ScanLine } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Skeleton } from "@/components/ui/skeleton";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";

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
  const date = new Intl.DateTimeFormat(i18n.language, {
    weekday: "long",
    day: "numeric",
    month: "long",
  }).format(new Date());

  return (
    <div className="grid gap-4">
      <section className="px-2 pt-4 pb-6 lg:pt-10">
        <p className="text-sm text-muted-foreground first-letter:uppercase">{date}</p>
        {me.isPending ? (
          <Skeleton className="mt-2 h-12 w-80 rounded-xl" />
        ) : (
          <h1 className="mt-1 text-4xl font-light tracking-tight text-balance sm:text-5xl">
            {t(greetingKey(), { name: firstName })}
          </h1>
        )}
        <p className="mt-3 text-muted-foreground">
          {waiting > 0 ? t("today.reviewWaiting", { count: waiting }) : t("today.allClear")}
        </p>
      </section>

      <div className="grid gap-4 xl:grid-cols-[1.4fr_1fr] xl:grid-rows-[auto_auto]">
        <Panel id="invoices" icon={<Receipt />} title={t("today.toPay")} to="/invoices" primary>
          <Empty text={t("today.payEmpty")} action={{ label: t("today.scanBill"), to: "/inbox" }} />
        </Panel>
        <Panel id="inbox" icon={<Inbox />} title={t("today.toReview")} to="/inbox">
          <ReviewList />
        </Panel>
        <Panel id="calendar" icon={<CalendarDays />} title={t("today.agenda")} to="/calendar">
          <Empty text={t("today.agendaEmpty")} />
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
    <section className={cn("panel flex flex-col p-5 sm:p-6", primary && "sm:p-8 xl:row-span-2")}>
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
    <div className="grid gap-4">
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

function ReviewList() {
  const { t, i18n } = useTranslation();
  const inbox = useInbox("open");
  const items = inbox.data?.items ?? [];
  if (inbox.isLoading) return <Skeleton className="h-16 rounded-2xl" />;
  if (!items.length) return <Empty text={t("today.reviewEmpty")} />;
  return (
    <ul className="-mx-2 grid">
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
