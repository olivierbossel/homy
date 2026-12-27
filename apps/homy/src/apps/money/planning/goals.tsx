import {
  type Account,
  currencyDigits,
  formatDate,
  formatMoney,
  type Goal,
  type NetWorthSeries,
  parseMoney,
  type Space,
  toDate,
  useAccounts,
  useCreateGoal,
  useCurrentHousehold,
  useDefaultSpace,
  useDeleteGoal,
  useGoals,
  useNetWorth,
  useOwnership,
  useUpdateGoal,
} from "@homy/core";
import { Pencil, Plus, Target, Trash2, TrendingUp } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenu, ItemMenuButton } from "@/components/item-menu";
import {
  FocusChip,
  SpaceMark,
  SpacePicker,
  useShareAction,
  useSpaceFilter,
} from "@/components/spaces";
import { TodayEmpty } from "@/components/today-panel";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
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
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";
import { MoneyHeader } from "../header";

const NONE = "none";

function amountText(v: number | null | undefined, currency: string) {
  const d = currencyDigits(currency);
  return v == null ? "" : (v / 10 ** d).toFixed(d);
}

/** Savings goals and net worth. */
export function GoalsPage() {
  const { t } = useTranslation();
  const [open, setOpen] = useState<Goal | "new" | null>(null);
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <MoneyHeader
        main={{
          label: t("planning.goals.new"),
          shortLabel: t("money.addShort"),
          icon: Plus,
          onSelect: () => setOpen("new"),
        }}
      />
      <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter) xl:grid-cols-2">
        <GoalsCard onEdit={setOpen} />
        <NetWorthCard />
      </div>
      {open && <GoalDialog goal={open === "new" ? null : open} onClose={() => setOpen(null)} />}
    </div>
  );
}

function GoalsCard({ onEdit }: { onEdit: (g: Goal) => void }) {
  const { t } = useTranslation();
  const goals = useGoals();
  const { shown, note } = useSpaceFilter(goals.data ?? [], "mb-4");
  return (
    <section className="panel flex flex-col p-(--panel-pad)" aria-labelledby="money-goals">
      <header className="mb-4 flex items-center gap-3">
        <span
          className="tile size-10 [&_svg]:size-4 [&_svg]:stroke-[1.75]"
          style={tileStyle("budget")}
        >
          <Target />
        </span>
        <h2 id="money-goals" className="flex-1 font-medium">
          {t("planning.goals.title")}
        </h2>
      </header>
      {note}
      {goals.isLoading ? (
        <Skeleton className="h-24 rounded-2xl" />
      ) : !shown.length ? (
        <TodayEmpty text={t("planning.goals.empty")} />
      ) : (
        <ul className="grid gap-5" aria-label={t("planning.goals.title")}>
          {shown.map((g) => (
            <GoalRow key={g.id} goal={g} onEdit={() => onEdit(g)} />
          ))}
        </ul>
      )}
    </section>
  );
}

function GoalRow({ goal: g, onEdit }: { goal: Goal; onEdit: () => void }) {
  const { t, i18n } = useTranslation();
  const del = useDeleteGoal();
  const money = (v: number) => formatMoney(v, g.currency, i18n.language);
  const remaining = Math.max(g.target_minor - g.saved_minor, 0);
  const share = useShareAction();
  const actions = [
    { label: t("planning.goals.edit"), icon: Pencil, onSelect: onEdit },
    share.action({ kind: "goal", id: g.id, name: g.name, spaceId: g.space_id }),
    share.space({ kind: "goal", id: g.id, name: g.name, spaceId: g.space_id }),
    {
      label: t("planning.goals.delete"),
      icon: Trash2,
      destructive: true,
      separated: true,
      onSelect: () =>
        del
          .mutateAsync(g.id)
          // The row is gone by then: the promise still settles, per-call callbacks would not.
          .then(() => toast.success(t("planning.goals.deleted")))
          .catch((e) => toast.error(errorMessage(e, t))),
    },
  ];
  return (
    <>
      {share.dialog}
      <ItemMenu actions={actions}>
        <li className="grid gap-2" aria-label={g.name}>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onEdit}
              className="flex min-w-0 flex-1 items-center gap-1.5 text-left font-medium"
            >
              <span className="truncate">{g.name}</span>
              <SpaceMark still spaceId={g.space_id} />
            </button>
            <span className="text-sm text-muted-foreground">
              {g.percent >= 100 ? t("planning.goals.reached") : `${g.percent} %`}
            </span>
            <ItemMenuButton
              actions={actions}
              label={t("planning.goals.actions", { name: g.name })}
              className="size-(--control-sm)"
            />
          </div>
          <div
            className="h-2 overflow-hidden rounded-full bg-secondary"
            role="progressbar"
            aria-label={g.name}
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={g.percent}
          >
            <div
              className={cn("h-full rounded-full bg-primary", g.percent >= 100 && "bg-success")}
              style={{ width: `${g.percent}%` }}
            />
          </div>
          <p className="numeral text-sm tabular-nums">
            {t("planning.goals.progress", {
              saved: money(g.saved_minor),
              target: money(g.target_minor),
            })}
          </p>
          <p className="text-xs text-muted-foreground">
            {[
              g.monthly_needed_minor != null &&
                g.target_date &&
                ((g.months_left ?? 0) < 0
                  ? t("planning.goals.late", { amount: money(remaining) })
                  : t("planning.goals.monthly", {
                      amount: money(g.monthly_needed_minor),
                      date: formatDate(g.target_date, i18n.language),
                    })),
              g.account_name,
              g.saved_as_of &&
                t("planning.goals.asOf", { date: formatDate(g.saved_as_of, i18n.language) }),
            ]
              .filter(Boolean)
              .join(" · ")}
          </p>
        </li>
      </ItemMenu>
    </>
  );
}

function GoalDialog({ goal, onClose }: { goal: Goal | null; onClose: () => void }) {
  const { t } = useTranslation();
  const own = useOwnership();
  const ids = useId();
  const household = useCurrentHousehold();
  const accounts = (useAccounts().data ?? []).filter((a: Account) => !a.archived);
  const create = useCreateGoal();
  const update = useUpdateGoal();
  const defaultSpace = useDefaultSpace();
  const [space, setSpace] = useState<Space>(goal?.space ?? defaultSpace);
  const [account, setAccount] = useState<string>(goal?.account_id ?? NONE);
  const linked = accounts.find((a) => a.id === account);
  const currency = goal?.currency ?? linked?.currency ?? household?.currency ?? "CHF";
  const [f, setF] = useState({
    name: goal?.name ?? "",
    target: amountText(goal?.target_minor, currency),
    date: goal?.target_date ?? "",
    saved: goal && !goal.account_id ? amountText(goal.saved_minor, currency) : "",
  });
  const pending = create.isPending || update.isPending;
  // A Family goal follows Family accounts only.
  const fits = (a: { space_id: string } | undefined) =>
    !!a &&
    (own(a.space_id) === "family" ||
      (space === "mine" ? own(a.space_id) === "mine" : a.space_id === space));
  const choices = accounts.filter(fits);
  const submit = () => {
    const target = parseMoney(f.target, currency);
    if (!f.name.trim() || target === null) return toast.error(t("validation.required"));
    const saved = account === NONE ? (parseMoney(f.saved, currency) ?? 0) : undefined;
    const done = { onSuccess: onClose, onError: (e: unknown) => toast.error(errorMessage(e, t)) };
    const body = {
      name: f.name.trim(),
      target_minor: target,
      target_date: f.date || null,
      account_id: account === NONE ? null : account,
      saved_minor: saved,
      space,
    };
    if (goal) update.mutate({ id: goal.id, ...body }, done);
    else create.mutate(body, done);
  };
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>
            {goal ? t("planning.goals.editTitle") : t("planning.goals.new")}
          </DialogTitle>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-name`}>{t("planning.goals.name")}</Label>
            <Input
              id={`${ids}-name`}
              autoFocus
              value={f.name}
              onChange={(e) => setF({ ...f, name: e.target.value })}
              className="h-11 rounded-xl"
            />
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-target`}>
                {t("planning.goals.target")} ({currency})
              </Label>
              <Input
                id={`${ids}-target`}
                inputMode="decimal"
                value={f.target}
                onChange={(e) => setF({ ...f, target: e.target.value })}
                className="h-11 rounded-xl"
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-date`}>{t("planning.goals.date")}</Label>
              <Input
                id={`${ids}-date`}
                type="date"
                value={f.date}
                onChange={(e) => setF({ ...f, date: e.target.value })}
                className="h-11 rounded-xl"
              />
            </div>
          </div>
          <div className="grid gap-2">
            <Label htmlFor={`${ids}-account`}>{t("planning.goals.account")}</Label>
            <Select value={account} onValueChange={setAccount}>
              <SelectTrigger id={`${ids}-account`} className="h-11 w-full rounded-xl">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value={NONE}>{t("planning.goals.noAccount")}</SelectItem>
                {choices.map((a) => (
                  <SelectItem key={a.id} value={a.id}>
                    {a.name}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          {account === NONE && (
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-saved`}>
                {t("planning.goals.saved")} ({currency})
              </Label>
              <Input
                id={`${ids}-saved`}
                inputMode="decimal"
                value={f.saved}
                onChange={(e) => setF({ ...f, saved: e.target.value })}
                className="h-11 rounded-xl"
              />
            </div>
          )}
          <SpacePicker
            value={space}
            onChange={(s) => {
              setSpace(s);
              const a = accounts.find((x) => x.id === account);
              if (
                a &&
                !(
                  own(a.space_id) === "family" ||
                  (s === "mine" ? own(a.space_id) === "mine" : a.space_id === s)
                )
              )
                setAccount(NONE);
            }}
          />
          <button type="submit" hidden />
        </form>
        <DialogFooter>
          <Button className="rounded-full px-5" disabled={pending} onClick={submit}>
            {t("planning.goals.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Net worth at the end of each month, from stated balances. */
function NetWorthCard() {
  const { t, i18n } = useTranslation();
  const nw = useNetWorth(12);
  const series = nw.data?.series ?? [];
  return (
    <section className="panel flex flex-col p-(--panel-pad)" aria-labelledby="money-net-worth">
      <header className="mb-4 flex items-center gap-3">
        <span
          className="tile size-10 [&_svg]:size-4 [&_svg]:stroke-[1.75]"
          style={tileStyle("accounts")}
        >
          <TrendingUp />
        </span>
        <h2 id="money-net-worth" className="flex-1 font-medium">
          {t("planning.netWorth.title")}
        </h2>
        <FocusChip className="h-(--control-sm) min-w-0" />
      </header>
      {nw.isLoading ? (
        <Skeleton className="h-40 rounded-2xl" />
      ) : series.length === 0 ? (
        <TodayEmpty text={t("planning.netWorth.empty")} />
      ) : (
        <div className="grid gap-6">
          {series.map((s) => (
            <Series key={s.currency} series={s} />
          ))}
          <div>
            <h3 className="mb-2 text-sm font-medium">{t("planning.netWorth.accounts")}</h3>
            <ul className="grid gap-1 text-sm">
              {nw.data?.accounts.map((a) => (
                <li key={a.id} className="flex items-baseline gap-3">
                  <span className="flex min-w-0 flex-1 items-center gap-2.5">
                    <span className="truncate">{a.name}</span>
                    <SpaceMark
                      spaceId={a.space_id}
                      item={{ kind: "account", id: a.id, name: a.name }}
                    />
                  </span>
                  <span
                    className={cn(
                      "numeral tabular-nums",
                      (a.balance_minor ?? 0) < 0 && "text-destructive",
                    )}
                  >
                    {a.balance_minor == null
                      ? t("planning.netWorth.noBalance")
                      : formatMoney(a.balance_minor, a.currency, i18n.language)}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        </div>
      )}
    </section>
  );
}

function Series({ series: s }: { series: NetWorthSeries }) {
  const { t, i18n } = useTranslation();
  const money = (v: number) => formatMoney(v, s.currency, i18n.language);
  const month = (m: string) =>
    new Intl.DateTimeFormat(i18n.language, { month: "short", year: "2-digit" }).format(
      toDate(`${m}-01`),
    );
  const values = s.points.map((p) => p.total_minor);
  const [lo, hi] = [Math.min(0, ...values), Math.max(0, ...values)];
  const span = hi - lo || 1;
  const [w, h] = [300, 100];
  const x = (i: number) => (s.points.length < 2 ? w / 2 : (i / (s.points.length - 1)) * w);
  const y = (v: number) => h - ((v - lo) / span) * h;
  const line = s.points.map((p, i) => `${x(i).toFixed(1)},${y(p.total_minor).toFixed(1)}`);
  const last = s.points[s.points.length - 1];
  return (
    <figure className="grid gap-2">
      <figcaption className="flex flex-wrap items-baseline gap-x-3">
        <span className="numeral text-3xl tabular-nums">{money(s.total_minor)}</span>
        <span className={cn("text-sm", s.change_minor < 0 ? "text-destructive" : "text-success")}>
          {t("planning.netWorth.change", {
            amount: `${s.change_minor > 0 ? "+" : ""}${money(s.change_minor)}`,
            months: s.points.length,
          })}
        </span>
      </figcaption>
      <svg
        viewBox={`0 0 ${w} ${h}`}
        preserveAspectRatio="none"
        className="h-28 w-full overflow-visible text-primary"
        role="img"
        aria-label={t("planning.netWorth.chart")}
      >
        {lo < 0 && (
          <line
            x1={0}
            x2={w}
            y1={y(0)}
            y2={y(0)}
            className="stroke-border"
            strokeDasharray="3 3"
            vectorEffect="non-scaling-stroke"
          />
        )}
        <polygon
          points={`0,${y(lo)} ${line.join(" ")} ${w},${y(lo)}`}
          className="fill-current opacity-10"
        />
        <polyline
          points={line.join(" ")}
          fill="none"
          stroke="currentColor"
          strokeWidth={2}
          strokeLinejoin="round"
          vectorEffect="non-scaling-stroke"
        />
      </svg>
      <div className="flex justify-between text-xs text-muted-foreground">
        <span>{s.points[0] && month(s.points[0].month)}</span>
        <span>{last && month(last.month)}</span>
      </div>
      {last && (
        <dl className="grid grid-cols-2 gap-2 text-sm">
          <div>
            <dt className="text-xs text-muted-foreground">{t("planning.netWorth.assets")}</dt>
            <dd className="numeral tabular-nums">{money(last.assets_minor)}</dd>
          </div>
          <div>
            <dt className="text-xs text-muted-foreground">{t("planning.netWorth.debts")}</dt>
            <dd className="numeral tabular-nums">{money(last.debts_minor)}</dd>
          </div>
        </dl>
      )}
      <table className="sr-only">
        <caption>{t("planning.netWorth.chart")}</caption>
        <tbody>
          {s.points.map((p) => (
            <tr key={p.month}>
              <th scope="row">{month(p.month)}</th>
              <td>{money(p.total_minor)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}
