import {
  extractionMoney,
  formatMoney,
  inboxTitle,
  useInbox,
  useIsGuest,
  useMe,
  useTodayCounts,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { Inbox } from "lucide-react";
import { useTranslation } from "react-i18next";
import { useApps } from "@/apps";
import { VisitorPhotosToday } from "@/apps/photos/visitor-photos";
import { ApprovalsPanel } from "@/components/approvals";
import { TodayEmpty, TodayPanel } from "@/components/today-panel";
import { Skeleton } from "@/components/ui/skeleton";

function greetingKey(d = new Date()) {
  const h = d.getHours();
  return h < 12 ? "greeting.morning" : h < 18 ? "greeting.afternoon" : "greeting.evening";
}

export function TodayPage() {
  const { t, i18n } = useTranslation();
  const me = useMe();
  const apps = useApps();
  const guest = useIsGuest();
  const firstName = me.data?.user.name.split(" ")[0] ?? "";
  const { waiting, urgent } = useTodayCounts();
  const date = new Intl.DateTimeFormat(i18n.language, {
    weekday: "long",
    day: "numeric",
    month: "long",
  }).format(new Date());
  // The primary card (bills) first, then the inbox, then the other apps' cards.
  const cards = apps.filter((a) => a.today);
  const primary = cards.filter((a) => a.today?.primary);
  const others = cards.filter((a) => !a.today?.primary);

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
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
          {apps.map((a) => a.TodayPill && <a.TodayPill key={a.id} />)}
        </div>
      </section>

      <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter) xl:grid-cols-[1.4fr_1fr] xl:grid-rows-[auto_auto_auto]">
        <ApprovalsPanel />
        <VisitorPhotosToday />
        {primary.map((a) => (
          <AppCard key={a.id} app={a} />
        ))}
        {!guest && (
          <TodayPanel id="inbox" icon={<Inbox />} title={t("today.toReview")} to="/inbox">
            <ReviewList />
          </TodayPanel>
        )}
        {others.map((a) => (
          <AppCard key={a.id} app={a} />
        ))}
      </div>
    </div>
  );
}

function AppCard({ app }: { app: ReturnType<typeof useApps>[number] }) {
  const { t } = useTranslation();
  if (!app.today) return null;
  const { Widget, title, primary } = app.today;
  return (
    <TodayPanel id={app.id} icon={<app.icon />} title={t(title)} to={app.path} primary={primary}>
      <Widget />
    </TodayPanel>
  );
}

function ReviewList() {
  const { t, i18n } = useTranslation();
  const inbox = useInbox("open");
  const items = inbox.data?.items ?? [];
  if (inbox.isLoading) return <Skeleton className="h-16 rounded-2xl" />;
  if (!items.length) return <TodayEmpty text={t("today.reviewEmpty")} />;
  return (
    <ul className="-mx-2 grid grid-cols-[minmax(0,1fr)]">
      {items.slice(0, 4).map((item) => (
        <li key={item.id}>
          <Link
            to="/inbox"
            className="flex items-center gap-3 rounded-row px-2 py-2.5 transition-colors hover:bg-accent/60"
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
