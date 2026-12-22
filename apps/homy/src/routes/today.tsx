import { useMe } from "@homy/core";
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
        <p className="mt-3 text-muted-foreground">{t("today.allClear")}</p>
      </section>

      <div className="grid gap-4 xl:grid-cols-[1.4fr_1fr] xl:grid-rows-[auto_auto]">
        <Panel id="invoices" icon={<Receipt />} title={t("today.toPay")} to="/invoices" primary>
          <Empty text={t("today.payEmpty")} action={{ label: t("today.scanBill"), to: "/inbox" }} />
        </Panel>
        <Panel id="inbox" icon={<Inbox />} title={t("today.toReview")} to="/inbox">
          <Empty text={t("today.reviewEmpty")} />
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
