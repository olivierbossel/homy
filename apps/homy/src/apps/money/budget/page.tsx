import {
  type BudgetItem,
  type BudgetLine,
  type BudgetMonth,
  type BudgetSuggestion,
  type Category,
  categoryName,
  currencyDigits,
  formatMoney,
  type MonthTotals,
  monthKey,
  parseMoney,
  type SpaceInfo,
  shiftMonth,
  toDate,
  useAccounts,
  useAddBudgetItem,
  useBudget,
  useBudgetHistory,
  useBudgetItems,
  useBudgetSuggestions,
  useCategories,
  useDefaultSpace,
  useDeleteBudgetItem,
  useSetBudget,
  useSetBudgetMonth,
  useSetBudgetPlan,
  useSpaceByWord,
  useSpaceSelection,
  useUpdateBudgetItem,
  useUpdateTransaction,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import {
  ChevronLeft,
  ChevronRight,
  CircleAlert,
  Loader2,
  Pencil,
  PiggyBank,
  Plus,
  Trash2,
  Wand2,
} from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { SpaceIcon } from "@/components/space-look";
import { SpaceMark, useSpaceName } from "@/components/spaces";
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Switch } from "@/components/ui/switch";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";
import { CategorySelect } from "../accounts/page";
import { MoneyHeader } from "../header";

function monthLabel(key: string, locale: string, short = false) {
  return new Intl.DateTimeFormat(locale, {
    month: short ? "short" : "long",
    year: short ? undefined : "numeric",
  }).format(toDate(`${key}-01`));
}

/** Minor units to the text of an amount field. */
function amountText(v: number | null | undefined, currency: string) {
  const d = currencyDigits(currency);
  return v == null ? "" : (v / 10 ** d).toFixed(d);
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
  const editable = useBudgetSpaces();
  const canEdit = editable.length > 0;
  const [editing, setEditing] = useState<Category | null>(null);
  const [item, setItem] = useState<BudgetItem | "new" | null>(null);
  const b = budget.data;
  const cur = b?.currency ?? "CHF";
  const money = (v: number) => formatMoney(v, cur, lang);
  const isCurrent = month === monthKey();
  const pace = b && isCurrent ? b.days_elapsed / b.days_in_month : undefined;
  const byId = new Map(categories.map((c) => [c.id, c]));
  const planned = (b?.lines ?? []).filter((l) => l.planned_minor != null);
  const unplanned = (b?.lines ?? []).filter((l) => l.planned_minor == null && l.spent_minor > 0);
  // What was spent in a space the member may plan for, in a category that space doesn't plan yet.
  const missing = suggestions.filter(
    (s) =>
      editable.some((e) => e.id === s.space_id) &&
      partOf(b?.lines, s.category_id, s.space_id)?.planned_minor == null,
  );

  const fill = async () => {
    try {
      for (const s of missing) {
        await setBudget.mutateAsync({
          space: s.space_id,
          categoryId: s.category_id,
          amount: s.amount_minor,
        });
      }
      toast.success(t("budget.filled", { count: missing.length }));
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
  };

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <MoneyHeader
        detail={monthLabel(month, lang)}
        barTools={
          <>
            <Button
              variant="ghost"
              size="icon"
              className="shrink-0"
              aria-label={t("budget.prev")}
              onClick={() => setMonth((m) => shiftMonth(m, -1))}
            >
              <ChevronLeft />
            </Button>
            <Button
              variant="ghost"
              size="icon"
              className="shrink-0"
              aria-label={t("budget.next")}
              onClick={() => setMonth((m) => shiftMonth(m, 1))}
            >
              <ChevronRight />
            </Button>
          </>
        }
      >
        <div className="flex flex-wrap items-center gap-2">
          <div className="flex items-center gap-1 rounded-full bg-secondary p-1 ring-1 ring-border">
            <Button
              variant="ghost"
              size="icon"
              className="size-(--control-sm) rounded-full"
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
              className="size-(--control-sm) rounded-full"
              aria-label={t("budget.next")}
              onClick={() => setMonth((m) => shiftMonth(m, 1))}
            >
              <ChevronRight />
            </Button>
          </div>
        </div>
      </MoneyHeader>
      {!canEdit && <p className="px-2 text-sm text-muted-foreground">{t("spaces.viewOnly")}</p>}

      {accounts && accounts.length === 0 ? (
        <section className="panel grid justify-items-center gap-4 px-6 py-14 text-center">
          <span className="tile size-12 [&_svg]:size-5" style={tileStyle("budget")}>
            <PiggyBank strokeWidth={1.75} />
          </span>
          <p className="max-w-md text-muted-foreground">{t("budget.noAccounts")}</p>
          <Link
            to="/money/accounts"
            className="relative text-sm font-medium underline after:absolute after:-inset-2.5 underline-offset-4"
          >
            {t("nav.accounts")}
          </Link>
        </section>
      ) : !b ? (
        <Skeleton className="h-48 rounded-3xl" />
      ) : (
        <>
          <section className="panel grid gap-6 p-(--panel-pad) lg:grid-cols-[1.2fr_1fr]">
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
            <section className="panel grid gap-3 p-(--panel-pad)">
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
                    className="h-(--control-sm) rounded-full px-4"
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

          {unplanned.length > 0 && (
            <section className="panel overflow-hidden">
              <h2 className="border-b border-border/60 p-4 font-medium sm:p-5">
                {t("budget.unplanned")}
              </h2>
              <ul className="divide-y divide-border/60">
                {unplanned.map((l) => {
                  const c = byId.get(l.category_id);
                  return (
                    c && (
                      <li
                        key={l.category_id}
                        className="flex items-center gap-3 px-5 py-3.5 sm:px-7"
                      >
                        <span className="flex min-w-0 flex-1 items-center gap-2">
                          <span className="truncate">{categoryName(c, t)}</span>
                          <PartMarks line={l} />
                        </span>
                        <span className="numeral tabular-nums">{money(l.spent_minor)}</span>
                        <Button
                          variant="ghost"
                          className="h-(--control-sm) rounded-full px-4 text-sm"
                          onClick={() => setEditing(c)}
                        >
                          <Plus />
                          <span className="max-sm:sr-only">{t("budget.setBudget")}</span>
                        </Button>
                      </li>
                    )
                  );
                })}
              </ul>
            </section>
          )}

          {b.uncategorized.length > 0 && (
            <Uncategorized month={b} categories={categories} currency={cur} />
          )}

          <PlannedCosts
            categories={categories}
            currency={cur}
            onAdd={() => setItem("new")}
            onEdit={setItem}
          />

          {planned.length === 0 && (
            <AddBudget categories={categories} lines={b.lines} onPick={setEditing} />
          )}
        </>
      )}

      <BudgetDialog
        key={`${editing?.id}-${month}`}
        category={editing}
        month={month}
        line={b?.lines.find((l) => l.category_id === editing?.id) ?? null}
        suggestions={suggestions.filter((s) => s.category_id === editing?.id)}
        spaces={editable}
        currency={cur}
        onClose={() => setEditing(null)}
      />
      <ItemDialog
        key={item === "new" ? "new" : item?.id}
        item={item}
        categories={categories}
        currency={cur}
        spaces={editable}
        onClose={() => setItem(null)}
      />
    </div>
  );
}

/** The selected spaces whose budget the member may change; the one new items go to first. */
function useBudgetSpaces(): SpaceInfo[] {
  const { selected } = useSpaceSelection();
  const preferred = useSpaceByWord()(useDefaultSpace())?.id;
  return selected
    .filter((s) => s.role === "edit")
    .sort((a, b) => Number(b.id === preferred) - Number(a.id === preferred));
}

/** What a space brings to a category of the budget. */
const partOf = (lines: BudgetLine[] | undefined, category: string | undefined, space: string) =>
  lines?.find((l) => l.category_id === category)?.parts.find((p) => p.space_id === space);

/** The icons of the other spaces a line adds up. */
function PartMarks({ line }: { line: BudgetLine }) {
  return (
    <span className="flex shrink-0 items-center gap-1">
      {line.parts.map((p) => (
        <SpaceMark key={p.space_id} still spaceId={p.space_id} />
      ))}
    </span>
  );
}

/** "Budget of Family": whose budget a change is for, when there is a choice. */
function BudgetSpaceField({
  id,
  spaces,
  value,
  onChange,
}: {
  id: string;
  spaces: SpaceInfo[];
  value: string;
  onChange: (space: string) => void;
}) {
  const { t } = useTranslation();
  const name = useSpaceName();
  if (spaces.length < 2) return null;
  return (
    <div className="grid gap-2">
      <Label htmlFor={id}>{t("spaces.budgetOf")}</Label>
      <Select value={value} onValueChange={onChange}>
        <SelectTrigger id={id} className="h-11 w-full rounded-xl">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {spaces.map((s) => (
            <SelectItem key={s.id} value={s.id}>
              <SpaceIcon space={s} slot />
              <span className="truncate">{name(s)}</span>
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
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
  const planned = line.available_minor ?? line.planned_minor ?? 0;
  const spent = Math.max(0, line.spent_minor);
  const money = (v: number) => formatMoney(v, currency, i18n.language);
  const over = spent > planned;
  const ratio = planned > 0 ? spent / planned : 0;
  // Fixed bills (rent, insurance) land in one go: only warn on clearly early, partial spending.
  const used = !over && ratio >= 0.97;
  const ahead = !over && !used && pace !== undefined && ratio > pace + 0.15;
  const heading =
    !over && line.projected_minor != null && line.projected_minor > planned * 1.05
      ? line.projected_minor
      : null;
  const notes = [
    line.override_minor != null && t("budget.thisMonthOnly"),
    line.carried_minor > 0 && t("budget.carried", { amount: money(line.carried_minor) }),
    line.carried_minor < 0 && t("budget.carriedOver", { amount: money(-line.carried_minor) }),
    line.items_minor > 0 && t("budget.withCosts", { amount: money(line.items_minor) }),
    heading != null && t("budget.heading", { amount: money(heading) }),
    line.last_month_minor > 0 && t("budget.lastMonth", { amount: money(line.last_month_minor) }),
  ].filter(Boolean);
  return (
    <li>
      <button
        type="button"
        onClick={onEdit}
        className="grid w-full gap-2 px-5 py-4 text-left transition-colors hover:bg-accent/40 sm:px-7"
      >
        <span className="flex items-baseline gap-3">
          <span className="flex min-w-0 flex-1 items-center gap-2 self-center">
            <span className="truncate font-medium">{categoryName(category, t)}</span>
            <PartMarks line={line} />
          </span>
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
        {notes.length > 0 && (
          <span className="text-xs text-muted-foreground">{notes.join(" · ")}</span>
        )}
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
          className="h-(--control-sm) rounded-full px-4"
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
                  className="group flex h-full flex-1 items-end justify-center rounded-t-md"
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
  month,
  line,
  suggestions,
  spaces,
  currency,
  onClose,
}: {
  category: Category | null;
  month: string;
  line: BudgetLine | null;
  suggestions: BudgetSuggestion[];
  /** Whose budget it may be; the first one to start with, unless another already plans it. */
  spaces: SpaceInfo[];
  currency: string;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const setBudget = useSetBudget();
  const setPlan = useSetBudgetPlan();
  const setMonthAmount = useSetBudgetMonth();
  const partIn = (id: string) => line?.parts.find((p) => p.space_id === id);
  const suggestedIn = (id: string) =>
    suggestions.find((s) => s.space_id === id)?.amount_minor ?? null;
  const [space, setSpace] = useState(
    () => (spaces.find((s) => partIn(s.id)?.planned_minor != null) ?? spaces[0])?.id ?? "",
  );
  const part = partIn(space);
  const suggestion = suggestedIn(space);
  const monthly = part?.monthly_minor ?? null;
  const [value, setValue] = useState(() => amountText(monthly ?? suggestion, currency));
  const [rollover, setRollover] = useState(part?.rollover ?? false);
  const [only, setOnly] = useState(() => amountText(part?.override_minor, currency));
  // Each space has its own amounts.
  const pickSpace = (id: string) => {
    const p = partIn(id);
    setSpace(id);
    setValue(amountText(p?.monthly_minor ?? suggestedIn(id), currency));
    setRollover(p?.rollover ?? false);
    setOnly(amountText(p?.override_minor, currency));
  };
  const busy = setPlan.isPending || setMonthAmount.isPending || setBudget.isPending;
  const save = async () => {
    if (!category) return;
    const amount = value.trim() ? parseMoney(value, currency) : null;
    const override = only.trim() ? parseMoney(only, currency) : null;
    if ((value.trim() && amount === null) || (only.trim() && override === null)) {
      return toast.error(t("validation.required"));
    }
    if (amount === null && override === null && monthly === null) {
      return toast.error(t("validation.required"));
    }
    try {
      if (amount !== null && (amount !== monthly || rollover !== (part?.rollover ?? false))) {
        await setPlan.mutateAsync({ space, categoryId: category.id, amount, rollover });
      }
      if (override !== (part?.override_minor ?? null)) {
        await setMonthAmount.mutateAsync({
          space,
          categoryId: category.id,
          month,
          amount: override,
        });
      }
      onClose();
    } catch (e) {
      toast.error(errorMessage(e, t));
    }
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
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            void save();
          }}
        >
          <BudgetSpaceField
            id={`${ids}-space`}
            spaces={spaces}
            value={space}
            onChange={pickSpace}
          />
          <div className="grid gap-2">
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
          </div>
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-only`}>
              {t("budget.onlyIn", { month: monthLabel(month, i18n.language) })} ({currency})
            </Label>
            <Input
              id={`${ids}-only`}
              inputMode="decimal"
              value={only}
              placeholder={value}
              onChange={(e) => setOnly(e.target.value)}
              className="h-11 rounded-xl"
            />
            <p className="text-xs text-muted-foreground">{t("budget.onlyHint")}</p>
          </div>
          <div className="flex items-start justify-between gap-4">
            <div className="grid gap-1">
              <Label variant="choice" htmlFor={`${ids}-rollover`}>
                {t("budget.rollover")}
              </Label>
              <p className="text-xs text-muted-foreground">{t("budget.rolloverHint")}</p>
            </div>
            <Switch id={`${ids}-rollover`} checked={rollover} onCheckedChange={setRollover} />
          </div>
          <button type="submit" hidden />
        </form>
        <DialogFooter>
          {monthly != null && category && (
            <Button
              variant="ghost"
              className="mr-auto rounded-full text-destructive hover:text-destructive"
              onClick={() =>
                setBudget.mutate(
                  { space, categoryId: category.id, amount: null },
                  { onSuccess: onClose, onError: (e) => toast.error(errorMessage(e, t)) },
                )
              }
            >
              {t("budget.remove")}
            </Button>
          )}
          <Button className="rounded-full px-5" onClick={() => void save()} disabled={busy}>
            {t("subs.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Spending with no category this month, sorted from here in one pick. */
function Uncategorized({
  month,
  categories,
  currency,
}: {
  month: { uncategorized: BudgetMonth["uncategorized"]; uncategorized_minor: number };
  categories: Category[];
  currency: string;
}) {
  const { t, i18n } = useTranslation();
  const update = useUpdateTransaction();
  const money = (v: number) => formatMoney(v, currency, i18n.language);
  const day = (d: string) =>
    new Intl.DateTimeFormat(i18n.language, { day: "numeric", month: "short" }).format(toDate(d));
  return (
    <section className="panel overflow-hidden" aria-labelledby="budget-uncategorized">
      <header className="flex items-baseline gap-3 border-b border-border/60 p-4 sm:p-5">
        <h2 id="budget-uncategorized" className="mr-auto font-medium">
          {t("budget.uncategorized")}
        </h2>
        <span className="numeral tabular-nums text-muted-foreground">
          {money(month.uncategorized_minor)}
        </span>
      </header>
      <ul className="divide-y divide-border/60">
        {month.uncategorized.map((tx) => (
          <li
            key={tx.id}
            className="flex flex-wrap items-center gap-x-3 gap-y-1 px-5 py-3.5 sm:px-7"
          >
            <span className="grid min-w-0 flex-1">
              <span className="flex items-center gap-2">
                <span className="truncate">{tx.payee}</span>
                <SpaceMark still spaceId={tx.space_id} />
              </span>
              <span className="truncate text-xs text-muted-foreground">
                {day(tx.booked_on)} · {tx.account_name}
              </span>
            </span>
            <span className="numeral tabular-nums">{money(-tx.amount_minor)}</span>
            <CategorySelect
              compact
              value={null}
              categories={categories}
              onChange={(category_id) =>
                category_id &&
                update.mutate(
                  { id: tx.id, category_id },
                  { onError: (e) => toast.error(errorMessage(e, t)) },
                )
              }
            />
          </li>
        ))}
      </ul>
    </section>
  );
}

/** Yearly and one-off costs, planned in the month they fall due or saved for month by month. */
function PlannedCosts({
  categories,
  currency,
  onAdd,
  onEdit,
}: {
  categories: Category[];
  currency: string;
  onAdd: () => void;
  onEdit: (item: BudgetItem) => void;
}) {
  const { t, i18n } = useTranslation();
  const items = useBudgetItems().data;
  const remove = useDeleteBudgetItem();
  const byId = new Map(categories.map((c) => [c.id, c]));
  const money = (v: number) => formatMoney(v, currency, i18n.language);
  const when = (i: BudgetItem) => {
    const due = monthLabel(i.month.slice(0, 7), i18n.language);
    const base = i.repeat === "yearly" ? t("budget.costs.yearly", { month: due }) : due;
    return i.spread
      ? `${base} · ${t("budget.costs.spreadFrom", { month: monthLabel(i.starts.slice(0, 7), i18n.language) })}`
      : base;
  };
  return (
    <section className="panel overflow-hidden" aria-labelledby="budget-costs">
      <header className="flex flex-wrap items-center gap-2 border-b border-border/60 p-4 sm:p-5">
        <div className="mr-auto grid gap-0.5">
          <h2 id="budget-costs" className="font-medium">
            {t("budget.costs.title")}
          </h2>
          <p className="text-sm text-muted-foreground">{t("budget.costs.hint")}</p>
        </div>
        <Button variant="outline" className="h-(--control-sm) rounded-full px-4" onClick={onAdd}>
          <Plus />
          {t("budget.costs.add")}
        </Button>
      </header>
      {!items ? (
        <Skeleton className="m-4 h-12 rounded-xl" />
      ) : items.length === 0 ? (
        <p className="p-4 text-sm text-muted-foreground sm:p-5">{t("budget.costs.empty")}</p>
      ) : (
        <ul className="divide-y divide-border/60">
          {items.map((i) => {
            const c = byId.get(i.category_id);
            const actions = [
              { label: t("budget.costs.edit"), icon: Pencil, onSelect: () => onEdit(i) },
              {
                label: t("budget.costs.delete"),
                icon: Trash2,
                destructive: true,
                separated: true,
                onSelect: () =>
                  remove.mutate(i.id, { onError: (e) => toast.error(errorMessage(e, t)) }),
              },
            ];
            return (
              <ItemMenu key={i.id} actions={actions}>
                <li className="flex items-center gap-2 pr-2">
                  <button
                    type="button"
                    onClick={() => onEdit(i)}
                    className="flex min-w-0 flex-1 items-center gap-3 px-5 py-3.5 text-left transition-colors hover:bg-accent/40 sm:px-7"
                  >
                    <span className="grid min-w-0 flex-1">
                      <span className="flex items-center gap-2">
                        <span className="truncate font-medium">{i.name}</span>
                        <SpaceMark still spaceId={i.space_id} />
                      </span>
                      <span className="truncate text-xs text-muted-foreground first-letter:uppercase">
                        {[c && categoryName(c, t), when(i)].filter(Boolean).join(" · ")}
                      </span>
                    </span>
                    <span className="numeral tabular-nums">{money(i.amount_minor)}</span>
                  </button>
                  <ItemMenuButton
                    actions={actions}
                    label={t("budget.costs.actions", { name: i.name })}
                  />
                </li>
              </ItemMenu>
            );
          })}
        </ul>
      )}
    </section>
  );
}

function ItemDialog({
  item,
  categories,
  currency,
  spaces,
  onClose,
}: {
  item: BudgetItem | "new" | null;
  categories: Category[];
  currency: string;
  spaces: SpaceInfo[];
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const ids = useId();
  const add = useAddBudgetItem();
  const update = useUpdateBudgetItem();
  const existing = item && item !== "new" ? item : null;
  const [space, setSpace] = useState(spaces[0]?.id ?? "");
  const [name, setName] = useState(existing?.name ?? "");
  const [category, setCategory] = useState<string | null>(existing?.category_id ?? null);
  const [amount, setAmount] = useState(amountText(existing?.amount_minor, currency));
  const [due, setDue] = useState(existing?.month.slice(0, 7) ?? shiftMonth(monthKey(), 1));
  const [repeat, setRepeat] = useState(existing?.repeat ?? "once");
  const [spread, setSpread] = useState(existing?.spread ?? false);
  const expenses = categories.filter((c) => c.kind === "expense");
  const save = () => {
    const minor = parseMoney(amount, currency);
    if (!name.trim() || !category || minor === null || minor <= 0 || !/^\d{4}-\d{2}$/.test(due)) {
      return toast.error(t("validation.required"));
    }
    const body = {
      name: name.trim(),
      category_id: category,
      amount_minor: minor,
      month: `${due}-01`,
      repeat,
      spread,
    };
    const done = { onSuccess: onClose, onError: (e: unknown) => toast.error(errorMessage(e, t)) };
    if (existing) update.mutate({ id: existing.id, ...body }, done);
    else add.mutate({ space, ...body }, done);
  };
  return (
    <Dialog open={!!item} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{existing ? existing.name : t("budget.costs.add")}</DialogTitle>
          <DialogDescription>{t("budget.costs.hint")}</DialogDescription>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            save();
          }}
        >
          {!existing && (
            <BudgetSpaceField
              id={`${ids}-space`}
              spaces={spaces}
              value={space}
              onChange={setSpace}
            />
          )}
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-name`}>{t("budget.costs.name")}</Label>
            <Input
              id={`${ids}-name`}
              value={name}
              autoFocus
              onChange={(e) => setName(e.target.value)}
              className="h-11 rounded-xl"
            />
          </div>
          <div className="grid gap-2 sm:grid-cols-2">
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-amount`}>
                {t("budget.costs.amount")} ({currency})
              </Label>
              <Input
                id={`${ids}-amount`}
                inputMode="decimal"
                value={amount}
                onChange={(e) => setAmount(e.target.value)}
                className="h-11 rounded-xl"
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-category`}>{t("accounts.category")}</Label>
              <CategorySelect
                id={`${ids}-category`}
                value={category}
                categories={expenses}
                onChange={setCategory}
                className="h-11 rounded-xl"
              />
            </div>
          </div>
          <div className="grid gap-2 sm:grid-cols-2">
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-due`}>{t("budget.costs.due")}</Label>
              <Input
                id={`${ids}-due`}
                type="month"
                value={due}
                onChange={(e) => setDue(e.target.value)}
                className="h-11 rounded-xl"
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-repeat`}>{t("budget.costs.repeat")}</Label>
              <Select value={repeat} onValueChange={setRepeat}>
                <SelectTrigger id={`${ids}-repeat`} className="h-11 w-full rounded-xl">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="once">{t("budget.costs.once")}</SelectItem>
                  <SelectItem value="yearly">{t("budget.costs.everyYear")}</SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>
          <div className="flex items-start justify-between gap-4">
            <div className="grid gap-1">
              <Label variant="choice" htmlFor={`${ids}-spread`}>
                {t("budget.costs.spread")}
              </Label>
              <p className="text-xs text-muted-foreground">{t("budget.costs.spreadHint")}</p>
            </div>
            <Switch id={`${ids}-spread`} checked={spread} onCheckedChange={setSpread} />
          </div>
          <button type="submit" hidden />
        </form>
        <DialogFooter>
          <Button
            className="rounded-full px-5"
            onClick={save}
            disabled={add.isPending || update.isPending}
          >
            {t("subs.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
