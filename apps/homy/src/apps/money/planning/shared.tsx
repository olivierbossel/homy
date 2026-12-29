import {
  currencyDigits,
  formatDate,
  formatMoney,
  isoDay,
  parseMoney,
  type Settlement,
  type SharedExpense,
  type Transaction,
  useAddSharedExpense,
  useCurrentHousehold,
  useDeleteSharedExpense,
  useMe,
  useMembers,
  useSettleUp,
  useSharedExpenses,
} from "@homy/core";
import { ArrowRight, HandCoins, Plus, Trash2, Users } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { MemberItem, MemberPicture } from "@/components/person";
import { TodayEmpty } from "@/components/today-panel";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label, Legend } from "@/components/ui/label";
import { Select, SelectContent, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { cn } from "@/lib/utils";
import { MoneyHeader } from "../header";

function amountText(v: number, currency: string) {
  const d = currencyDigits(currency);
  return (v / 10 ** d).toFixed(d);
}

/** Who paid what for whom, and who owes whom. */
export function SharedPage() {
  const { t } = useTranslation();
  const [adding, setAdding] = useState(false);
  useOpenParam("/money/shared", undefined, { new: () => setAdding(true) });
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <MoneyHeader
        main={{
          label: t("planning.shared.add"),
          shortLabel: t("money.addShort"),
          icon: Plus,
          onSelect: () => setAdding(true),
        }}
      />
      <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter) xl:grid-cols-2">
        <BalancesCard />
        <ExpensesCard />
      </div>
      {adding && <SharedExpenseDialog onClose={() => setAdding(false)} />}
    </div>
  );
}

function BalancesCard() {
  const { t, i18n } = useTranslation();
  const shared = useSharedExpenses();
  const [settling, setSettling] = useState<Settlement | null>(null);
  const me = useMe().data?.user.id;
  const role = useCurrentHousehold()?.role;
  // Members record their own payments; the owner and admins anyone's.
  const canSettle = (p: Settlement) =>
    p.from === me || p.to === me || role === "owner" || role === "admin";
  const s = shared.data;
  return (
    <section
      className="panel flex flex-col p-(--panel-pad)"
      aria-labelledby="money-shared-balances"
    >
      <header className="mb-4 flex items-center gap-3">
        <span
          className="tile size-10 [&_svg]:size-4 [&_svg]:stroke-[1.75]"
          style={tileStyle("budget")}
        >
          <HandCoins />
        </span>
        <h2 id="money-shared-balances" className="flex-1 font-medium">
          {t("planning.shared.balances")}
        </h2>
      </header>
      {!s ? (
        <Skeleton className="h-24 rounded-2xl" />
      ) : s.settle.length === 0 ? (
        <TodayEmpty text={t("planning.shared.even")} />
      ) : (
        <div className="grid gap-5">
          <ul className="grid gap-2" aria-label={t("planning.shared.balances")}>
            {s.settle.map((p) => {
              const text = t("planning.shared.owes", {
                from: p.from_name,
                to: p.to_name,
                amount: formatMoney(p.amount_minor, p.currency, i18n.language),
              });
              return (
                <li key={`${p.from}-${p.to}-${p.currency}`} className="flex items-center gap-3">
                  <span className="min-w-0 flex-1 text-sm">{text}</span>
                  {canSettle(p) && (
                    <Button
                      variant="secondary"
                      className="h-(--control-sm) rounded-full px-4"
                      aria-label={`${t("planning.shared.settle")}: ${text}`}
                      onClick={() => setSettling(p)}
                    >
                      {t("planning.shared.settle")}
                    </Button>
                  )}
                </li>
              );
            })}
          </ul>
          <dl className="grid gap-1 border-t border-border/60 pt-3 text-sm">
            {s.balances.map((b) => (
              <div key={`${b.user_id}-${b.currency}`} className="flex items-baseline gap-3">
                <dt className="min-w-0 flex-1 truncate">{b.name}</dt>
                <dd
                  className={cn(
                    "numeral tabular-nums",
                    b.net_minor < 0 ? "text-destructive" : "text-success",
                  )}
                >
                  {b.net_minor < 0
                    ? t("planning.shared.owesAmount", {
                        amount: formatMoney(-b.net_minor, b.currency, i18n.language),
                      })
                    : t("planning.shared.isOwed", {
                        amount: formatMoney(b.net_minor, b.currency, i18n.language),
                      })}
                </dd>
              </div>
            ))}
          </dl>
        </div>
      )}
      {settling && <SettleDialog payment={settling} onClose={() => setSettling(null)} />}
    </section>
  );
}

function ExpensesCard() {
  const { t } = useTranslation();
  const shared = useSharedExpenses();
  const list = shared.data?.expenses ?? [];
  return (
    <section
      className="panel flex flex-col p-(--panel-pad)"
      aria-labelledby="money-shared-expenses"
    >
      <header className="mb-3 flex items-center gap-3">
        <span
          className="tile size-10 [&_svg]:size-4 [&_svg]:stroke-[1.75]"
          style={tileStyle("accounts")}
        >
          <Users />
        </span>
        <h2 id="money-shared-expenses" className="flex-1 font-medium">
          {t("planning.shared.expenses")}
        </h2>
      </header>
      {shared.isLoading ? (
        <Skeleton className="h-24 rounded-2xl" />
      ) : list.length === 0 ? (
        <TodayEmpty text={t("planning.shared.empty")} />
      ) : (
        <ul className="-mx-2 grid" aria-label={t("planning.shared.expenses")}>
          {list.map((e) => (
            <ExpenseRow key={e.id} expense={e} />
          ))}
        </ul>
      )}
    </section>
  );
}

function ExpenseRow({ expense: e }: { expense: SharedExpense }) {
  const { t, i18n } = useTranslation();
  const del = useDeleteSharedExpense();
  const money = formatMoney(e.amount_minor, e.currency, i18n.language);
  const title =
    e.kind === "settlement"
      ? t("planning.shared.settlement", {
          from: e.paid_by_name,
          to: e.shares[0]?.name ?? "",
        })
      : e.description || t("planning.shared.title");
  const actions = [
    {
      label: t("planning.shared.delete"),
      icon: Trash2,
      destructive: true,
      onSelect: () => del.mutate(e.id, { onError: (err) => toast.error(errorMessage(err, t)) }),
    },
  ];
  return (
    <ItemMenu actions={actions}>
      <li className="flex items-center gap-3 rounded-row px-2 py-2.5" aria-label={title}>
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium">{title}</p>
          <p className="truncate text-xs text-muted-foreground">
            {[
              formatDate(e.booked_on, i18n.language),
              e.kind === "expense" &&
                t("planning.shared.paid", { name: e.paid_by_name, amount: money }),
              e.kind === "expense" && e.shares.map((s) => s.name).join(", "),
            ]
              .filter(Boolean)
              .join(" · ")}
          </p>
        </div>
        <span className="numeral shrink-0 tabular-nums">{money}</span>
        <ItemMenuButton
          actions={actions}
          label={t("planning.shared.actions", { name: title })}
          className="size-(--control-sm)"
        />
      </li>
    </ItemMenu>
  );
}

/** Record an expense paid for others; from a bank transaction when `tx` is given. */
export function SharedExpenseDialog({ tx, onClose }: { tx?: Transaction; onClose: () => void }) {
  const { t } = useTranslation();
  const ids = useId();
  const me = useMe().data?.user.id;
  const household = useCurrentHousehold();
  const members = useMembers().data ?? [];
  const add = useAddSharedExpense();
  const currency = tx?.currency ?? household?.currency ?? "CHF";
  const [f, setF] = useState({
    description: tx ? tx.payee || tx.description : "",
    amount: tx ? amountText(Math.abs(tx.amount_minor), currency) : "",
    date: tx?.booked_on ?? isoDay(),
  });
  const [paidBy, setPaidBy] = useState<string | undefined>(undefined);
  const [left, setLeft] = useState<string[]>([]);
  const who = members.map((m) => m.user_id).filter((u) => !left.includes(u));
  const submit = () => {
    const amount = parseMoney(f.amount, currency);
    if (amount === null || amount <= 0 || who.length === 0)
      return toast.error(t("validation.required"));
    add.mutate(
      {
        description: f.description.trim() || null,
        amount_minor: amount,
        currency,
        booked_on: f.date || null,
        paid_by: paidBy ?? me ?? null,
        members: who,
        transaction_id: tx?.id ?? null,
      },
      {
        onSuccess: () => {
          toast.success(t("planning.shared.added"));
          onClose();
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  };
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>
            {tx ? t("planning.shared.withHousehold") : t("planning.shared.add")}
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
            <Label htmlFor={`${ids}-what`}>{t("planning.shared.description")}</Label>
            <Input
              id={`${ids}-what`}
              autoFocus
              value={f.description}
              onChange={(e) => setF({ ...f, description: e.target.value })}
              className="h-11 rounded-xl"
            />
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-amount`}>
                {t("planning.shared.amount")} ({currency})
              </Label>
              <Input
                id={`${ids}-amount`}
                inputMode="decimal"
                value={f.amount}
                onChange={(e) => setF({ ...f, amount: e.target.value })}
                className="h-11 rounded-xl"
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-date`}>{t("planning.shared.date")}</Label>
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
            <Label htmlFor={`${ids}-paid`}>{t("planning.shared.paidBy")}</Label>
            <Select value={paidBy ?? me ?? ""} onValueChange={setPaidBy}>
              <SelectTrigger id={`${ids}-paid`} className="h-11 w-full rounded-xl">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {members.map((m) => (
                  <MemberItem key={m.user_id} userId={m.user_id} name={m.name} />
                ))}
              </SelectContent>
            </Select>
          </div>
          <fieldset className="grid gap-2">
            <Legend>{t("planning.shared.split")}</Legend>
            {members.map((m) => (
              <div key={m.user_id} className="flex items-center gap-3 text-sm">
                <Checkbox
                  id={`${ids}-split-${m.user_id}`}
                  checked={!left.includes(m.user_id)}
                  onCheckedChange={(on) =>
                    setLeft((l) => (on ? l.filter((u) => u !== m.user_id) : [...l, m.user_id]))
                  }
                />
                <Label
                  variant="choice"
                  htmlFor={`${ids}-split-${m.user_id}`}
                  className="font-normal"
                >
                  <MemberPicture userId={m.user_id} name={m.name} />
                  {m.name}
                </Label>
              </div>
            ))}
          </fieldset>
          <button type="submit" hidden />
        </form>
        <DialogFooter>
          <Button className="rounded-full px-5" disabled={add.isPending} onClick={submit}>
            {t("planning.shared.add")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function SettleDialog({ payment: p, onClose }: { payment: Settlement; onClose: () => void }) {
  const { t } = useTranslation();
  const ids = useId();
  const settle = useSettleUp();
  const [amount, setAmount] = useState(amountText(p.amount_minor, p.currency));
  const submit = () => {
    const v = parseMoney(amount, p.currency);
    if (v === null || v <= 0) return toast.error(t("validation.required"));
    settle.mutate(
      { from: p.from, to: p.to, amount_minor: v, currency: p.currency },
      {
        onSuccess: () => {
          toast.success(t("planning.shared.settled"));
          onClose();
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  };
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("planning.shared.settleTitle")}</DialogTitle>
        </DialogHeader>
        <p className="flex items-center gap-2 text-sm">
          <span>{p.from_name}</span>
          <ArrowRight className="size-4 text-muted-foreground" aria-hidden />
          <span>{p.to_name}</span>
        </p>
        <form
          className="grid gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <Label htmlFor={`${ids}-amount`}>
            {t("planning.shared.amount")} ({p.currency})
          </Label>
          <Input
            id={`${ids}-amount`}
            inputMode="decimal"
            autoFocus
            value={amount}
            onChange={(e) => setAmount(e.target.value)}
            className="h-11 rounded-xl"
          />
          <button type="submit" hidden />
        </form>
        <DialogFooter>
          <Button className="rounded-full px-5" disabled={settle.isPending} onClick={submit}>
            {t("planning.shared.settle")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
