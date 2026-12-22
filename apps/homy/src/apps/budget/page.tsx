import {
  type BudgetLine,
  type Category,
  categoryName,
  currencyDigits,
  formatMoney,
  type MonthTotals,
  monthKey,
  parseMoney,
  shiftMonth,
  toDate,
  useAccounts,
  useBudget,
  useBudgetHistory,
  useBudgetSuggestions,
  useCategories,
  useSetBudget,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import {
  ChevronLeft,
  ChevronRight,
  CircleAlert,
  Loader2,
  PiggyBank,
  Plus,
  Wand2,
} from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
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
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";

function monthLabel(key: string, locale: string, short = false) {
  return new Intl.DateTimeFormat(locale, {
    month: short ? "short" : "long",
    year: short ? undefined : "numeric",
  }).format(toDate(`${key}-01`));
}

/** A thin single-ink meter; over budget switches to the status colour (always with a label). */
export function Meter({
  value,
  max,
  pace,
  className,
}: {
  value: number;
  max: number;
  pace?: number;
  className?: string;
}) {
  const ratio = max > 0 ? Math.min(1, Math.max(0, value) / max) : 0;
  const over = value > max && max > 0;
  return (
    <div className={cn("relative h-2 rounded-full bg-secondary", className)} aria-hidden>
      <div
        className={cn("h-full rounded-full", over ? "bg-destructive" : "bg-foreground/80")}
        style={{ width: `${ratio * 100}%` }}
      />
      {pace !== undefined && pace > 0 && pace < 1 && (
        <div
          className="absolute -top-1 -bottom-1 w-0.5 rounded-full bg-foreground/40"
          style={{ left: `calc(${pace * 100}% - 1px)` }}
        />
      )}
    </div>
  );
}

export function BudgetPage() {
  const { t, i18n } = useTranslation();
  const lang = i18n.language;
  const [month, setMonth] = useState(monthKey());
  const budget = useBudget(month);
  const categories = useCategories().data ?? [];
  const accounts = useAccounts().data;
  const suggestions = useBudgetSuggestions(month).data ?? [];
  const setBudget = useSetBudget();
  const [editing, setEditing] = useState<Category | null>(null);
  const b = budget.data;
  const cur = b?.currency ?? "CHF";
  const money = (v: number) => formatMoney(v, cur, lang);
  const isCurrent = month === monthKey();
  const pace = b && isCurrent ? b.days_elapsed / b.days_in_month : undefined;
  const byId = new Map(categories.map((c) => [c.id, c]));
  const planned = (b?.lines ?? []).filter((l) => l.planned_minor != null);
  const unplanned = (b?.lines ?? []).filter((l) => l.planned_minor == null && l.spent_minor > 0);
  const missing = suggestions.filter((s) => !planned.some((p) => p.category_id === s.category_id));

  const fill = async () => {
    try {
      for (const s of missing) {
        await setBudget.mutateAsync({ categoryId: s.category_id, amount: s.amount_minor });
      }
      toast.success(t("budget.filled", { count: missing.length }));
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };

  return (
    <div className="grid gap-4">
      <header className="flex flex-wrap items-end justify-between gap-3 px-2 pt-4 pb-2 lg:pt-10">
        <h1 className="min-w-0 text-4xl font-light tracking-tight">{t("nav.budget")}</h1>
        <div className="flex items-center gap-1 rounded-full bg-secondary p-1 ring-1 ring-border">
          <Button
            variant="ghost"
            size="icon"
            className="size-9 rounded-full"
            aria-label={t("budget.prev")}
            onClick={() => setMonth((m) => shiftMonth(m, -1))}
          >
            <ChevronLeft />
          </Button>
          <span className="min-w-32 text-center text-sm font-medium first-letter:uppercase">
            {monthLabel(month, lang)}
          </span>
          <Button
            variant="ghost"
            size="icon"
            className="size-9 rounded-full"
            aria-label={t("budget.next")}
            onClick={() => setMonth((m) => shiftMonth(m, 1))}
          >
            <ChevronRight />
          </Button>
        </div>
      </header>

      {accounts && accounts.length === 0 ? (
        <section className="panel grid justify-items-center gap-4 px-6 py-14 text-center">
          <span className="tile size-12 [&_svg]:size-5" style={tileStyle("budget")}>
            <PiggyBank strokeWidth={1.75} />
          </span>
          <p className="max-w-md text-muted-foreground">{t("budget.noAccounts")}</p>
          <Link to="/accounts" className="text-sm font-medium underline underline-offset-4">
            {t("nav.accounts")}
          </Link>
        </section>
      ) : !b ? (
        <Skeleton className="h-48 rounded-3xl" />
      ) : (
        <>
          <section className="panel grid gap-6 p-6 sm:p-8 lg:grid-cols-[1.2fr_1fr]">
            <div className="grid content-start gap-4">
              <div className="flex items-center gap-4">
                <span className="tile size-12 [&_svg]:size-5" style={tileStyle("budget")}>
                  <PiggyBank strokeWidth={1.75} />
                </span>
                <div>
                  <p className="text-sm text-muted-foreground">{t("budget.spent")}</p>
                  <p className="numeral text-4xl tabular-nums sm:text-5xl">
                    {money(b.spent_minor)}
                  </p>
                </div>
              </div>
              {b.planned_minor > 0 ? (
                <div className="grid gap-2">
                  <Meter value={b.spent_minor} max={b.planned_minor} pace={pace} className="h-3" />
                  {b.spent_minor > b.planned_minor && (
                    <p className="flex items-center gap-1.5 text-sm text-destructive">
                      <CircleAlert className="size-4" />
                      {t("budget.overBy", { amount: money(b.spent_minor - b.planned_minor) })}
                    </p>
                  )}
                  <p className="flex flex-wrap justify-between gap-x-4 text-sm text-muted-foreground">
                    <span>{t("budget.spentOf", { planned: money(b.planned_minor) })}</span>
                    <span className="tabular-nums">
                      {t("budget.income", { amount: money(b.income_minor) })}
                    </span>
                  </p>
                  {pace !== undefined && (
                    <p className="flex items-center gap-2 text-xs text-muted-foreground">
                      <span className="inline-block h-3 w-0.5 rounded-full bg-foreground/40" />
                      {t("budget.pace")}
                    </p>
                  )}
                </div>
              ) : (
                <p className="text-sm text-muted-foreground">
                  {t("budget.noPlan")} · {t("budget.income", { amount: money(b.income_minor) })}
                </p>
              )}
            </div>
            <HistoryChart month={month} currency={cur} onPick={setMonth} />
          </section>

          {planned.length === 0 && (
            <section className="panel grid gap-3 p-6 sm:p-8">
              <h2 className="text-lg font-medium">{t("budget.emptyTitle")}</h2>
              <p className="max-w-prose text-sm text-muted-foreground">{t("budget.empty")}</p>
            </section>
          )}

          {(planned.length > 0 || missing.length > 0) && (
            <section className="panel overflow-hidden">
              <header className="flex flex-wrap items-center gap-2 border-b border-border/60 p-4 sm:p-5">
                <h2 className="mr-auto font-medium">{t("budget.planned")}</h2>
                {missing.length > 0 && (
                  <Button
                    variant="outline"
                    className="h-10 rounded-full px-4"
                    disabled={setBudget.isPending}
                    onClick={fill}
                  >
                    {setBudget.isPending ? <Loader2 className="animate-spin" /> : <Wand2 />}
                    {t("budget.fill")}
                  </Button>
                )}
              </header>
              <ul className="divide-y divide-border/60">
                {planned.map((l) => {
                  const c = byId.get(l.category_id);
                  return (
                    c && (
                      <PlannedRow
                        key={l.category_id}
                        line={l}
                        category={c}
                        pace={pace}
                        currency={cur}
                        onEdit={() => setEditing(c)}
                      />
                    )
                  );
                })}
              </ul>
            </section>
          )}

          {(unplanned.length > 0 || b.uncategorized_minor > 0) && (
            <section className="panel overflow-hidden">
              <h2 className="border-b border-border/60 p-4 font-medium sm:p-5">
                {t("budget.unplanned")}
              </h2>
              <ul className="divide-y divide-border/60">
                {unplanned.map((l) => {
                  const c = byId.get(l.category_id);
                  return (
                    c && (
                      <li key={l.category_id} className="flex items-center gap-3 px-4 py-3 sm:px-5">
                        <span className="min-w-0 flex-1 truncate">{categoryName(c, t)}</span>
                        <span className="numeral tabular-nums">{money(l.spent_minor)}</span>
                        <Button
                          variant="ghost"
                          className="h-9 rounded-full px-3 text-sm"
                          onClick={() => setEditing(c)}
                        >
                          <Plus />
                          <span className="max-sm:sr-only">{t("budget.setBudget")}</span>
                        </Button>
                      </li>
                    )
                  );
                })}
                {b.uncategorized_minor > 0 && (
                  <li className="flex items-center gap-3 px-4 py-3 sm:px-5">
                    <Link
                      to="/accounts"
                      className="min-w-0 flex-1 truncate text-muted-foreground underline-offset-4 hover:underline"
                    >
                      {t("budget.uncategorized")}
                    </Link>
                    <span className="numeral tabular-nums text-muted-foreground">
                      {money(b.uncategorized_minor)}
                    </span>
                    <span className="w-9 sm:w-[7.5rem]" />
                  </li>
                )}
              </ul>
            </section>
          )}

          {planned.length === 0 && (
            <AddBudget categories={categories} lines={b.lines} onPick={setEditing} />
          )}
        </>
      )}

      <BudgetDialog
        category={editing}
        current={b?.lines.find((l) => l.category_id === editing?.id)?.planned_minor ?? null}
        suggestion={suggestions.find((s) => s.category_id === editing?.id)?.amount_minor ?? null}
        currency={cur}
        onClose={() => setEditing(null)}
      />
    </div>
  );
}

function PlannedRow({
  line,
  category,
  pace,
  currency,
  onEdit,
}: {
  line: BudgetLine;
  category: Category;
  pace?: number;
  currency: string;
  onEdit: () => void;
}) {
  const { t, i18n } = useTranslation();
  const planned = line.planned_minor ?? 0;
  const spent = Math.max(0, line.spent_minor);
  const money = (v: number) => formatMoney(v, currency, i18n.language);
  const over = spent > planned;
  const ratio = planned > 0 ? spent / planned : 0;
  // Fixed bills (rent, insurance) land in one go: only warn on clearly early, partial spending.
  const used = !over && ratio >= 0.97;
  const ahead = !over && !used && pace !== undefined && ratio > pace + 0.15;
  return (
    <li>
      <button
        type="button"
        onClick={onEdit}
        className="grid w-full gap-2 px-4 py-3.5 text-left transition-colors hover:bg-accent/40 sm:px-5"
      >
        <span className="flex items-baseline gap-3">
          <span className="min-w-0 flex-1 truncate font-medium">{categoryName(category, t)}</span>
          <span className="numeral tabular-nums">
            {money(spent)}
            <span className="text-sm text-muted-foreground"> / {money(planned)}</span>
          </span>
        </span>
        <Meter value={spent} max={planned} pace={pace} />
        <span
          className={cn(
            "flex items-center gap-1.5 text-xs",
            over ? "text-destructive" : ahead ? "text-warning-foreground" : "text-muted-foreground",
          )}
        >
          {(over || ahead) && <CircleAlert className="size-3.5" />}
          {over
            ? t("budget.overBy", { amount: money(spent - planned) })
            : ahead
              ? `${t("budget.ahead")} · ${t("budget.left", { amount: money(planned - spent) })}`
              : used
                ? t("budget.used")
                : t("budget.left", { amount: money(planned - spent) })}
        </span>
      </button>
    </li>
  );
}

function AddBudget({
  categories,
  lines,
  onPick,
}: {
  categories: Category[];
  lines: BudgetLine[];
  onPick: (c: Category) => void;
}) {
  const { t, i18n } = useTranslation();
  const free = categories
    .filter(
      (c) =>
        c.kind === "expense" &&
        !lines.some((l) => l.category_id === c.id && l.planned_minor != null),
    )
    .sort((a, b) => categoryName(a, t).localeCompare(categoryName(b, t), i18n.language));
  return (
    <div className="flex flex-wrap gap-2">
      {free.map((c) => (
        <Button
          key={c.id}
          variant="outline"
          className="h-10 rounded-full px-4"
          onClick={() => onPick(c)}
        >
          <Plus />
          {categoryName(c, t)}
        </Button>
      ))}
    </div>
  );
}

function HistoryChart({
  month,
  currency,
  onPick,
}: {
  month: string;
  currency: string;
  onPick: (m: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const history = useBudgetHistory(month).data;
  if (!history) return <Skeleton className="h-40 rounded-2xl" />;
  const max = Math.max(1, ...history.map((h) => h.spent_minor));
  const money = (v: number) => formatMoney(v, currency, i18n.language);
  const key = (h: MonthTotals) => h.month.slice(0, 7);
  return (
    <figure className="grid content-end gap-2">
      <figcaption className="text-sm text-muted-foreground">{t("budget.history")}</figcaption>
      <div className="flex h-36 items-end gap-2 border-b border-border/70">
        {history.map((h) => {
          const active = key(h) === month;
          return (
            <Tooltip key={h.month}>
              <TooltipTrigger asChild>
                <button
                  type="button"
                  onClick={() => onPick(key(h))}
                  aria-label={`${monthLabel(key(h), i18n.language)}: ${money(h.spent_minor)}`}
                  className="group flex h-full flex-1 items-end justify-center rounded-t-md focus-visible:outline-2"
                >
                  <span
                    className={cn(
                      "w-full max-w-8 rounded-t-[4px] transition-colors",
                      active ? "bg-foreground" : "bg-foreground/25 group-hover:bg-foreground/45",
                    )}
                    style={{ height: `${Math.max(2, (h.spent_minor / max) * 100)}%` }}
                  />
                </button>
              </TooltipTrigger>
              <TooltipContent className="grid gap-0.5 text-xs">
                <span className="font-medium first-letter:uppercase">
                  {monthLabel(key(h), i18n.language)}
                </span>
                <span className="tabular-nums">
                  {t("budget.historySpent")} {money(h.spent_minor)}
                </span>
                <span className="tabular-nums">
                  {t("budget.historyIncome")} {money(h.income_minor)}
                </span>
              </TooltipContent>
            </Tooltip>
          );
        })}
      </div>
      <div className="flex gap-2" aria-hidden>
        {history.map((h) => (
          <span
            key={h.month}
            className={cn(
              "flex-1 text-center text-xs text-muted-foreground",
              key(h) === month && "font-medium text-foreground",
            )}
          >
            {monthLabel(key(h), i18n.language, true)}
          </span>
        ))}
      </div>
      <table className="sr-only">
        <caption>{t("budget.history")}</caption>
        <thead>
          <tr>
            <th>{t("budget.month")}</th>
            <th>{t("budget.historySpent")}</th>
            <th>{t("budget.historyIncome")}</th>
          </tr>
        </thead>
        <tbody>
          {history.map((h) => (
            <tr key={h.month}>
              <td>{monthLabel(key(h), i18n.language)}</td>
              <td>{money(h.spent_minor)}</td>
              <td>{money(h.income_minor)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}

function BudgetDialog({
  category,
  current,
  suggestion,
  currency,
  onClose,
}: {
  category: Category | null;
  current: number | null;
  suggestion: number | null;
  currency: string;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const setBudget = useSetBudget();
  const [value, setValue] = useState("");
  useEffect(() => {
    if (!category) return;
    const v = current ?? suggestion;
    const d = currencyDigits(currency);
    setValue(v == null ? "" : (v / 10 ** d).toFixed(d));
  }, [category, current, suggestion, currency]);
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const save = () => {
    const amount = parseMoney(value, currency);
    if (amount === null || !category) return toast.error(t("validation.required"));
    setBudget.mutate({ categoryId: category.id, amount }, { onSuccess: onClose, onError });
  };
  return (
    <Dialog open={!!category} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{category ? categoryName(category, t) : ""}</DialogTitle>
          <DialogDescription>
            {suggestion != null
              ? `${t("budget.fill")}: ${formatMoney(suggestion, currency, i18n.language)}`
              : t("budget.monthlyAmount")}
          </DialogDescription>
        </DialogHeader>
        <form
          className="grid gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            save();
          }}
        >
          <Label htmlFor={`${ids}-amount`}>
            {t("budget.monthlyAmount")} ({currency})
          </Label>
          <Input
            id={`${ids}-amount`}
            inputMode="decimal"
            autoFocus
            value={value}
            onChange={(e) => setValue(e.target.value)}
            className="h-11 rounded-xl"
          />
        </form>
        <DialogFooter>
          {current != null && category && (
            <Button
              variant="ghost"
              className="mr-auto rounded-full text-destructive hover:text-destructive"
              onClick={() =>
                setBudget.mutate(
                  { categoryId: category.id, amount: null },
                  { onSuccess: onClose, onError },
                )
              }
            >
              {t("budget.remove")}
            </Button>
          )}
          <Button className="rounded-full px-5" onClick={save} disabled={setBudget.isPending}>
            {t("subs.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
