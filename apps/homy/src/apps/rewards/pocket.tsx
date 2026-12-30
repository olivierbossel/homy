import {
  formatDate,
  formatMoney,
  isoDay,
  type Pocket,
  parseMoney,
  useAddPocketEntry,
  usePocketEntries,
  useSetAllowance,
} from "@homy/core";
import { PiggyBank, Plus } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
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
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";

/** The entries shown until the member asks for all of them. */
const SHOWN = 8;

type EntryMode = "add" | "spend" | "allowance" | null;

/** A member's money: the balance, the allowance of a child, and what came in and went out. */
export function PocketCard({
  pocket,
  parent,
  child,
}: {
  pocket: Pocket;
  /** The one who looks may add money. */
  parent: boolean;
  child: boolean;
}) {
  const { t, i18n } = useTranslation();
  const entries = usePocketEntries(pocket.user_id);
  const setAllowance = useSetAllowance();
  const [mode, setMode] = useState<EntryMode>(null);
  const [all, setAll] = useState(false);
  const money = (v: number) => formatMoney(v, pocket.currency, i18n.language);
  const a = pocket.allowance;
  const history = entries.data ?? [];

  const stop = () =>
    setAllowance.mutate(
      { userId: pocket.user_id, allowance: null },
      {
        onSuccess: () => toast.success(t("pocket.saved")),
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );

  return (
    <section
      className="panel grid min-w-0 grid-cols-[minmax(0,1fr)] gap-5 p-(--panel-pad)"
      aria-label={pocket.name}
    >
      <div className="flex items-center gap-4">
        <span className="tile size-12 [&_svg]:size-5" style={tileStyle("rewards")}>
          <PiggyBank strokeWidth={1.75} />
        </span>
        <div className="min-w-0 flex-1">
          <p className="truncate text-sm text-muted-foreground">
            {pocket.name} · {t("pocket.balance")}
          </p>
          <p className="numeral text-4xl tabular-nums" data-testid="pocket-balance">
            {money(pocket.balance_minor)}
          </p>
        </div>
      </div>

      {child && (
        <p className="text-sm text-muted-foreground">
          {a
            ? `${t("pocket.allowanceEvery", { amount: money(a.amount_minor), every: t(`pocket.${a.every}`) })} · ${t("pocket.nextPay", { date: formatDate(a.next_on, i18n.language) })}`
            : t("pocket.allowanceNone")}
        </p>
      )}

      <div className="flex flex-wrap gap-2">
        {parent && (
          <Button size="sm" className="rounded-full" onClick={() => setMode("add")}>
            <Plus />
            {t("pocket.add")}
          </Button>
        )}
        <Button
          size="sm"
          variant="outline"
          className="rounded-full"
          onClick={() => setMode("spend")}
        >
          {t("pocket.spent")}
        </Button>
        {parent && child && (
          <Button
            size="sm"
            variant="outline"
            className="rounded-full"
            onClick={() => setMode("allowance")}
          >
            {t("pocket.setAllowance")}
          </Button>
        )}
        {parent && child && a && (
          <Button
            size="sm"
            variant="destructive-ghost"
            className="rounded-full"
            onClick={stop}
            disabled={setAllowance.isPending}
          >
            {t("pocket.stopAllowance")}
          </Button>
        )}
      </div>

      <div>
        <h2 className="mb-2 text-sm font-medium text-muted-foreground">{t("pocket.history")}</h2>
        {history.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t("pocket.historyEmpty")}</p>
        ) : (
          <ul className="grid grid-cols-[minmax(0,1fr)] gap-1.5 text-sm">
            {history.slice(0, all ? undefined : SHOWN).map((e) => (
              <li key={e.id} className="flex items-baseline gap-3">
                <span className="w-16 shrink-0 whitespace-nowrap text-muted-foreground tabular-nums">
                  {formatDate(e.on_date, i18n.language, { day: "numeric", month: "short" })}
                </span>
                <span className="min-w-0 flex-1 truncate">
                  {e.note || t(`pocket.kinds.${e.kind}`)}
                </span>
                <span
                  className={cn(
                    "shrink-0 whitespace-nowrap tabular-nums",
                    e.amount_minor < 0 && "text-muted-foreground",
                  )}
                >
                  {e.amount_minor > 0 ? "+" : ""}
                  {money(e.amount_minor)}
                </span>
              </li>
            ))}
          </ul>
        )}
        {!all && history.length > SHOWN && (
          <Button variant="ghost" size="sm" className="mt-2 -ml-3" onClick={() => setAll(true)}>
            {t("rewards.showAll", { count: history.length })}
          </Button>
        )}
      </div>

      {mode === "allowance" && <AllowanceDialog pocket={pocket} onClose={() => setMode(null)} />}
      {(mode === "add" || mode === "spend") && (
        <EntryDialog pocket={pocket} spend={mode === "spend"} onClose={() => setMode(null)} />
      )}
    </section>
  );
}

function EntryDialog({
  pocket,
  spend,
  onClose,
}: {
  pocket: Pocket;
  spend: boolean;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const id = useId();
  const add = useAddPocketEntry();
  const [amount, setAmount] = useState("");
  const [note, setNote] = useState("");

  const save = (e: React.FormEvent) => {
    e.preventDefault();
    const minor = parseMoney(amount, pocket.currency);
    if (!minor) return toast.error(t("errors.generic"));
    add.mutate(
      { userId: pocket.user_id, amount_minor: minor, kind: spend ? "spend" : "gift", note },
      {
        onSuccess: () => {
          toast.success(t("pocket.saved"));
          onClose();
        },
        onError: (err) => toast.error(errorMessage(err, t)),
      },
    );
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form onSubmit={save} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>
              {spend ? t("pocket.spent") : t("pocket.add")} · {pocket.name}
            </DialogTitle>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor={`${id}-amount`}>
              {t("pocket.amount")} ({pocket.currency})
            </Label>
            <Input
              id={`${id}-amount`}
              inputMode="decimal"
              value={amount}
              onChange={(e) => setAmount(e.target.value)}
              required
              autoFocus
            />
          </div>
          <div className="grid gap-2">
            <Label htmlFor={`${id}-note`}>{t("pocket.note")}</Label>
            <Input id={`${id}-note`} value={note} onChange={(e) => setNote(e.target.value)} />
          </div>
          <DialogFooter>
            <Button type="submit" disabled={add.isPending || !amount.trim()}>
              {t("rewards.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

function AllowanceDialog({ pocket, onClose }: { pocket: Pocket; onClose: () => void }) {
  const { t } = useTranslation();
  const id = useId();
  const set = useSetAllowance();
  const a = pocket.allowance;
  const [amount, setAmount] = useState(a ? String(a.amount_minor / 100) : "");
  const [every, setEvery] = useState<"week" | "month">((a?.every as "week" | "month") ?? "week");
  const [next, setNext] = useState(a?.next_on ?? isoDay());

  const save = (e: React.FormEvent) => {
    e.preventDefault();
    const minor = parseMoney(amount, pocket.currency);
    if (!minor || minor <= 0) return toast.error(t("errors.generic"));
    set.mutate(
      { userId: pocket.user_id, allowance: { amount_minor: minor, every, next_on: next } },
      {
        onSuccess: () => {
          toast.success(t("pocket.saved"));
          onClose();
        },
        onError: (err) => toast.error(errorMessage(err, t)),
      },
    );
  };

  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <form onSubmit={save} className="grid gap-4">
          <DialogHeader>
            <DialogTitle>
              {t("pocket.setAllowance")} · {pocket.name}
            </DialogTitle>
          </DialogHeader>
          <div className="grid gap-4 sm:grid-cols-2">
            <div className="grid gap-2">
              <Label htmlFor={`${id}-amount`}>
                {t("pocket.amount")} ({pocket.currency})
              </Label>
              <Input
                id={`${id}-amount`}
                inputMode="decimal"
                value={amount}
                onChange={(e) => setAmount(e.target.value)}
                required
                autoFocus
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor={`${id}-every`}>{t("pocket.every")}</Label>
              <Select value={every} onValueChange={(v) => setEvery(v as "week" | "month")}>
                <SelectTrigger id={`${id}-every`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="week">{t("pocket.week")}</SelectItem>
                  <SelectItem value="month">{t("pocket.month")}</SelectItem>
                </SelectContent>
              </Select>
            </div>
          </div>
          <div className="grid gap-2">
            <Label htmlFor={`${id}-next`}>{t("pocket.firstPay")}</Label>
            <Input
              id={`${id}-next`}
              type="date"
              value={next}
              onChange={(e) => setNext(e.target.value)}
              required
            />
          </div>
          <DialogFooter>
            <Button type="submit" disabled={set.isPending || !amount.trim()}>
              {t("rewards.save")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
