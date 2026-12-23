import {
  type AccountForecast,
  categoryName,
  currencyDigits,
  formatDate,
  formatMoney,
  type MoneyAlert,
  type MoneySettings,
  parseMoney,
  toDate,
  useCategories,
  useCurrentHousehold,
  useDismissAlert,
  useForecast,
  useMoneyAlerts,
  useMoneySettings,
  useMonthReview,
  useSetMoneySettings,
  useUpdateAccount,
} from "@homy/core";
import { useNavigate } from "@tanstack/react-router";
import { ArrowRight, BellRing, CircleAlert, EyeOff, Settings2, TrendingDown } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { TodayEmpty } from "@/components/today-panel";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { Switch } from "@/components/ui/switch";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";
import { type MoneySection, moneyPath } from "./sections";

const shortDate = (d: string, lang: string) =>
  formatDate(d, lang, { day: "numeric", month: "short" });

function amountText(v: number | null | undefined, currency: string) {
  const d = currencyDigits(currency);
  return v == null ? "" : (v / 10 ** d).toFixed(d);
}

/** Where an alert leads to. */
function alertSection(a: MoneyAlert): MoneySection {
  switch (a.kind) {
    case "category_spike":
      return "budget";
    case "new_recurring":
    case "price_increase":
      return "recurring";
    default:
      return a.transaction_id || a.account_id ? "accounts" : "companies";
  }
}

/** One alert as a sentence, in the member's language. */
export function useAlertText() {
  const { t, i18n } = useTranslation();
  const categories = useCategories().data ?? [];
  return (a: MoneyAlert) => {
    const money = (v: number | null | undefined) =>
      v == null ? "" : formatMoney(v, a.currency, i18n.language);
    const category = a.category_id ? categories.find((c) => c.id === a.category_id) : undefined;
    return t(`insights.alert.${a.kind}`, {
      label: category ? categoryName(category, t) : a.label,
      amount: money(a.amount_minor),
      previous: money(a.previous_minor),
      date: shortDate(a.on, i18n.language),
    });
  };
}

/** The member's alerts, each with its actions. */
export function AlertsList({ limit }: { limit?: number }) {
  const { t } = useTranslation();
  const alerts = useMoneyAlerts();
  const dismiss = useDismissAlert();
  const navigate = useNavigate();
  const text = useAlertText();
  if (alerts.isLoading) return <Skeleton className="h-16 rounded-2xl" />;
  const list = (alerts.data ?? []).slice(0, limit);
  if (!list.length) return <TodayEmpty text={t("insights.noAlerts")} />;
  return (
    <ul className="-mx-2 grid grid-cols-[minmax(0,1fr)]" aria-label={t("insights.alerts")}>
      {list.map((a) => {
        const sentence = text(a);
        const open = () => void navigate({ to: moneyPath(alertSection(a)) });
        const actions = [
          { label: t(`insights.open.${alertSection(a)}`), icon: ArrowRight, onSelect: open },
          {
            label: t("insights.dismiss"),
            icon: EyeOff,
            separated: true,
            onSelect: () =>
              dismiss.mutate(a.key, { onError: (e) => toast.error(errorMessage(e, t)) }),
          },
        ];
        const warn = a.kind === "low_balance" || a.kind === "double_charge";
        return (
          <ItemMenu key={a.key} actions={actions}>
            <li className="flex items-start gap-1">
              <button
                type="button"
                onClick={open}
                className="flex min-w-0 flex-1 items-start gap-3 rounded-2xl px-2 py-2.5 text-left transition-colors hover:bg-accent/60"
              >
                <CircleAlert
                  className={cn(
                    "mt-0.5 size-4 shrink-0",
                    warn ? "text-warning-foreground" : "text-muted-foreground",
                  )}
                  aria-hidden
                />
                <span className="min-w-0 flex-1 text-sm">{sentence}</span>
              </button>
              <ItemMenuButton
                actions={actions}
                label={t("insights.actions", { text: sentence })}
                className="size-9"
              />
            </li>
          </ItemMenu>
        );
      })}
    </ul>
  );
}

/** Alerts, with the member's alert settings. */
export function AlertsCard() {
  const { t } = useTranslation();
  const [settings, setSettings] = useState(false);
  return (
    <section className="panel flex flex-col p-5 sm:p-6" aria-labelledby="money-alerts">
      <header className="mb-3 flex items-center gap-3">
        <span
          className="tile size-9 [&_svg]:size-4 [&_svg]:stroke-[1.75]"
          style={tileStyle("budget")}
        >
          <BellRing />
        </span>
        <h2 id="money-alerts" className="flex-1 font-medium">
          {t("insights.alerts")}
        </h2>
        <Button
          variant="ghost"
          size="icon"
          className="size-9 rounded-full text-muted-foreground"
          aria-label={t("insights.settings.title")}
          onClick={() => setSettings(true)}
        >
          <Settings2 className="size-4" />
        </Button>
      </header>
      <AlertsList />
      <SettingsDialog open={settings} onClose={() => setSettings(false)} />
    </section>
  );
}

/** Where each account is heading until the end of the month. */
export function ForecastCard() {
  const { t, i18n } = useTranslation();
  const forecast = useForecast();
  const f = forecast.data;
  return (
    <section className="panel flex flex-col p-5 sm:p-6" aria-labelledby="money-forecast">
      <header className="mb-1 flex items-center gap-3">
        <span
          className="tile size-9 [&_svg]:size-4 [&_svg]:stroke-[1.75]"
          style={tileStyle("accounts")}
        >
          <TrendingDown />
        </span>
        <h2 id="money-forecast" className="flex-1 font-medium">
          {t("insights.forecast.title")}
        </h2>
      </header>
      {!f ? (
        <Skeleton className="h-24 rounded-2xl" />
      ) : f.accounts.length === 0 ? (
        <TodayEmpty text={t("insights.forecast.empty")} />
      ) : (
        <>
          <p className="mb-3 text-sm text-muted-foreground">
            {t("insights.forecast.until", { date: formatDate(f.until, i18n.language) })}
          </p>
          <ul className="grid gap-5">
            {f.accounts.map((a) => (
              <AccountLine key={a.account_id} forecast={a} />
            ))}
          </ul>
        </>
      )}
    </section>
  );
}

function AccountLine({ forecast: a }: { forecast: AccountForecast }) {
  const { t, i18n } = useTranslation();
  const [all, setAll] = useState(false);
  const [warn, setWarn] = useState(false);
  const money = (v: number) => formatMoney(v, a.currency, i18n.language);
  const shown = all ? a.events : a.events.slice(0, 4);
  return (
    <li className="grid gap-2" aria-label={a.name}>
      <div className="flex items-baseline gap-3">
        <span className="min-w-0 flex-1 truncate font-medium">{a.name}</span>
        <Button
          variant="ghost"
          className="h-8 rounded-full px-3 text-xs text-muted-foreground"
          onClick={() => setWarn(true)}
        >
          {a.low_balance_minor == null
            ? t("insights.forecast.setWarning")
            : t("insights.forecast.warning", { amount: money(a.low_balance_minor) })}
        </Button>
      </div>
      <dl className="grid grid-cols-3 gap-2 text-sm">
        <div>
          <dt className="text-xs text-muted-foreground">{t("insights.forecast.today")}</dt>
          <dd className="numeral tabular-nums">{money(a.start_minor)}</dd>
        </div>
        <div>
          <dt className="text-xs text-muted-foreground">
            {t("insights.forecast.lowest", { date: shortDate(a.low_on, i18n.language) })}
          </dt>
          <dd
            className={cn(
              "numeral tabular-nums",
              (a.below || a.low_minor < 0) && "text-destructive",
            )}
          >
            {money(a.low_minor)}
          </dd>
        </div>
        <div>
          <dt className="text-xs text-muted-foreground">{t("insights.forecast.end")}</dt>
          <dd className="numeral tabular-nums">{money(a.end_minor)}</dd>
        </div>
      </dl>
      {a.below && a.low_balance_minor != null && (
        <p className="flex items-center gap-1.5 text-sm text-destructive">
          <CircleAlert className="size-4" />
          {t("insights.forecast.below", { amount: money(a.low_balance_minor) })}
        </p>
      )}
      {a.events.length > 0 && (
        <ul className="grid gap-1 border-t border-border/60 pt-2 text-sm">
          {shown.map((e) => (
            <li key={`${e.kind}-${e.on}-${e.label}`} className="flex items-baseline gap-3">
              <span className="w-14 shrink-0 text-xs text-muted-foreground">
                {shortDate(e.on, i18n.language)}
              </span>
              <span className="min-w-0 flex-1 truncate">
                {e.label}
                <span className="text-muted-foreground">
                  {" · "}
                  {t(`insights.forecast.kind.${e.kind}`)}
                </span>
              </span>
              <span className={cn("numeral tabular-nums", e.amount_minor > 0 && "text-success")}>
                {money(e.amount_minor)}
              </span>
            </li>
          ))}
          {a.events.length > 4 && (
            <li>
              <Button
                variant="link"
                className="h-auto px-0 text-xs"
                onClick={() => setAll((v) => !v)}
              >
                {all
                  ? t("insights.forecast.less")
                  : t("insights.forecast.more", { count: a.events.length - 4 })}
              </Button>
            </li>
          )}
        </ul>
      )}
      <p className="text-xs text-muted-foreground">
        {t("insights.forecast.from", {
          amount: money(a.balance_minor),
          date: formatDate(a.balance_as_of, i18n.language),
        })}
      </p>
      {warn && <WarningDialog forecast={a} onClose={() => setWarn(false)} />}
    </li>
  );
}

function WarningDialog({
  forecast: a,
  onClose,
}: {
  forecast: AccountForecast;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const update = useUpdateAccount();
  const [value, setValue] = useState(amountText(a.low_balance_minor, a.currency));
  const save = (low: number | null) =>
    update.mutate(
      { id: a.account_id, low_balance_minor: low },
      { onSuccess: onClose, onError: (e) => toast.error(errorMessage(e, t)) },
    );
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{a.name}</DialogTitle>
          <DialogDescription>{t("insights.forecast.warningHint")}</DialogDescription>
        </DialogHeader>
        <form
          className="grid gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            const v = parseMoney(value, a.currency);
            if (v === null) return toast.error(t("validation.required"));
            save(v);
          }}
        >
          <Label htmlFor={`${ids}-low`}>
            {t("insights.forecast.warnBelow")} ({a.currency})
          </Label>
          <Input
            id={`${ids}-low`}
            inputMode="decimal"
            autoFocus
            value={value}
            onChange={(e) => setValue(e.target.value)}
            className="h-11 rounded-xl"
          />
          <button type="submit" hidden />
        </form>
        <DialogFooter>
          {a.low_balance_minor != null && (
            <Button
              variant="ghost"
              className="mr-auto rounded-full"
              disabled={update.isPending}
              onClick={() => save(null)}
            >
              {t("insights.forecast.noWarning")}
            </Button>
          )}
          <Button
            className="rounded-full px-5"
            disabled={update.isPending}
            onClick={() => {
              const v = parseMoney(value, a.currency);
              if (v === null) return toast.error(t("validation.required"));
              save(v);
            }}
          >
            {t("subs.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Last month, against its plan and the month before. */
export function ReviewCard() {
  const { t, i18n } = useTranslation();
  const r = useMonthReview().data;
  const categories = useCategories().data ?? [];
  if (!r || r.spent_minor <= 0) return null;
  const money = (v: number) => formatMoney(v, r.currency, i18n.language);
  const month = new Intl.DateTimeFormat(i18n.language, { month: "long" }).format(toDate(r.month));
  const diff = r.spent_minor - r.previous_minor;
  return (
    <section className="panel grid gap-4 p-5 sm:p-6" aria-labelledby="money-review">
      <header className="grid gap-1">
        <h2 id="money-review" className="font-medium first-letter:uppercase">
          {t("insights.review.title", { month })}
        </h2>
        <p className="numeral text-3xl tabular-nums">{money(r.spent_minor)}</p>
        <p className="text-sm text-muted-foreground">
          {[
            r.previous_minor > 0 &&
              (diff < 0
                ? t("insights.review.less", { amount: money(-diff) })
                : diff > 0
                  ? t("insights.review.more", { amount: money(diff) })
                  : t("insights.review.same")),
            r.planned_minor != null &&
              t("insights.review.plan", { amount: money(r.planned_minor) }),
            t("insights.review.income", { amount: money(r.income_minor) }),
          ]
            .filter(Boolean)
            .join(" · ")}
        </p>
      </header>
      <ul className="grid gap-1.5 text-sm" aria-label={t("money.whereItWent")}>
        {r.categories.map((c) => {
          const cat = categories.find((x) => x.id === c.category_id);
          const pct =
            c.previous_minor > 0
              ? Math.round(((c.spent_minor - c.previous_minor) * 100) / c.previous_minor)
              : null;
          return (
            <li key={c.category_id} className="flex items-baseline gap-3">
              <span className="min-w-0 flex-1 truncate">{cat ? categoryName(cat, t) : c.name}</span>
              {pct !== null && pct !== 0 && (
                <span className="text-xs text-muted-foreground tabular-nums">
                  {pct > 0 ? "+" : ""}
                  {pct}%
                </span>
              )}
              <span className="numeral tabular-nums">{money(c.spent_minor)}</span>
            </li>
          );
        })}
      </ul>
      {r.largest.length > 0 && (
        <p className="text-sm text-muted-foreground">
          {t("insights.review.largest")}:{" "}
          {r.largest.map((p) => `${p.label} ${money(p.amount_minor)}`).join(", ")}
        </p>
      )}
    </section>
  );
}

const KINDS = [
  "category_spike",
  "new_recurring",
  "price_increase",
  "double_charge",
  "large_transaction",
  "low_balance",
] as const;

function SettingsDialog({ open, onClose }: { open: boolean; onClose: () => void }) {
  const { t } = useTranslation();
  const current = useMoneySettings().data;
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("insights.settings.title")}</DialogTitle>
          <DialogDescription>{t("insights.settings.hint")}</DialogDescription>
        </DialogHeader>
        {current ? (
          <SettingsForm key={JSON.stringify(current)} current={current} onClose={onClose} />
        ) : (
          <Skeleton className="h-48 rounded-2xl" />
        )}
      </DialogContent>
    </Dialog>
  );
}

function SettingsForm({ current, onClose }: { current: MoneySettings; onClose: () => void }) {
  const { t } = useTranslation();
  const ids = useId();
  const save = useSetMoneySettings();
  const currency = useCurrentHousehold()?.currency ?? "CHF";
  const [s, setS] = useState<MoneySettings>(current);
  const [large, setLarge] = useState(amountText(current.large_minor, currency));
  const toggle = (k: keyof MoneySettings, label: string, hint?: string) => (
    <div key={k} className="flex items-start justify-between gap-4">
      <div className="grid gap-0.5">
        <Label htmlFor={`${ids}-${k}`}>{label}</Label>
        {hint && <p className="text-xs text-muted-foreground">{hint}</p>}
      </div>
      <Switch
        id={`${ids}-${k}`}
        checked={!!s[k]}
        onCheckedChange={(v) => setS((p) => ({ ...p, [k]: v }))}
      />
    </div>
  );
  const submit = () => {
    const v = parseMoney(large, currency);
    if (v === null || v <= 0) return toast.error(t("validation.required"));
    save.mutate(
      { ...s, large_minor: v },
      { onSuccess: onClose, onError: (e) => toast.error(errorMessage(e, t)) },
    );
  };
  return (
    <>
      <form
        className="grid gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        <fieldset className="grid gap-3">
          <legend className="mb-2 text-sm font-medium">{t("insights.settings.which")}</legend>
          {KINDS.map((k) => toggle(k, t(`insights.settings.kind.${k}`)))}
        </fieldset>
        <div className="grid gap-2">
          <Label htmlFor={`${ids}-large`}>
            {t("insights.settings.large")} ({currency})
          </Label>
          <Input
            id={`${ids}-large`}
            inputMode="decimal"
            value={large}
            disabled={!s.large_transaction}
            onChange={(e) => setLarge(e.target.value)}
            className="h-11 rounded-xl"
          />
        </div>
        <fieldset className="grid gap-3 border-t border-border/60 pt-4">
          <legend className="sr-only">{t("insights.settings.chat")}</legend>
          {toggle("push_alerts", t("insights.settings.push"), t("insights.settings.pushHint"))}
          {toggle(
            "monthly_review",
            t("insights.settings.review"),
            t("insights.settings.reviewHint"),
          )}
        </fieldset>
        <button type="submit" hidden />
      </form>
      <DialogFooter>
        <Button className="rounded-full px-5" disabled={save.isPending} onClick={submit}>
          {t("subs.save")}
        </Button>
      </DialogFooter>
    </>
  );
}
