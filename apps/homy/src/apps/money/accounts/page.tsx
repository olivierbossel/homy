import {
  type Account,
  type AccountKind,
  accountKinds,
  balanceTotals,
  type Category,
  categoryName,
  currencyDigits,
  formatDate,
  formatMoney,
  isoDay,
  parseMoney,
  type Space,
  type Transaction,
  useAccountBalances,
  useAccounts,
  useAddBalance,
  useCategories,
  useCategorize,
  useCreateAccount,
  useCreateTransaction,
  useCurrentHousehold,
  useDefaultSpace,
  useDeleteAccount,
  useDeleteBalance,
  useDeleteTransaction,
  useImportStatement,
  useSpaceWord,
  useTransaction,
  useTransactions,
  useUpdateAccount,
  useUpdateTransaction,
} from "@homy/core";
import type { TFunction } from "i18next";
import {
  ArrowLeftRight,
  Expand,
  FileDown,
  Landmark,
  Loader2,
  MoreHorizontal,
  Pencil,
  Plus,
  Search,
  Sparkles,
  Trash2,
  Users,
} from "lucide-react";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { SourceDocumentLink } from "@/components/source-document-link";
import { SpaceMark, SpacePicker, useShareAction } from "@/components/spaces";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogActions,
  DialogBody,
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
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Skeleton } from "@/components/ui/skeleton";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { type OpenParam, useOpenParam } from "@/lib/open-param";
import { cn } from "@/lib/utils";
import { MoneyHeader } from "../header";
import { SharedExpenseDialog } from "../planning/shared";

const NONE = "__none__";

const toMajor = (minor: number, currency: string) =>
  (minor / 10 ** currencyDigits(currency)).toFixed(currencyDigits(currency));

/** Signed amount: money in gets a "+", money out stays plain (no red: spending is normal). */
function signedMoney(minor: number, currency: string, locale: string) {
  const s = formatMoney(Math.abs(minor), currency, locale);
  return minor > 0 ? `+ ${s}` : `− ${s}`;
}

export function AccountsPage() {
  const { t, i18n } = useTranslation();
  const share = useShareAction();
  const accounts = useAccounts();
  const [selected, setSelected] = useState<string | null>(null);
  const [editing, setEditing] = useState<Account | "new" | null>(null);
  const [importing, setImporting] = useState(false);
  const [words, setWords] = useState("");
  const linked = useOpenParam(
    "/money/accounts",
    undefined,
    { new: () => setEditing("new") },
    {
      q: setWords,
    },
  );
  const main = useCurrentHousehold()?.currency ?? "CHF";
  const list = accounts.data ?? [];
  const active = list.filter((a) => !a.archived);
  const totals = useMemo(
    () =>
      balanceTotals(active).totals.sort(([a], [b]) =>
        a === main ? -1 : b === main ? 1 : a.localeCompare(b),
      ),
    [active, main],
  );

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <MoneyHeader
        main={{
          label: t("accounts.new"),
          shortLabel: t("money.addShort"),
          icon: Plus,
          onSelect: () => setEditing("new"),
        }}
        extra={
          list.length > 0 && {
            label: t("accounts.import"),
            icon: FileDown,
            onSelect: () => setImporting(true),
          }
        }
      />

      {accounts.isLoading ? (
        <Skeleton className="h-36 rounded-3xl" />
      ) : list.length === 0 ? (
        <section className="panel grid justify-items-center gap-4 px-6 py-14 text-center">
          <span className="tile size-12 [&_svg]:size-5" style={tileStyle("accounts")}>
            <Landmark strokeWidth={1.75} />
          </span>
          <p className="max-w-md text-muted-foreground">{t("accounts.empty")}</p>
          <Button className="h-11 rounded-full px-5" onClick={() => setEditing("new")}>
            <Plus />
            {t("accounts.new")}
          </Button>
        </section>
      ) : (
        <div className="-mx-1 flex snap-x gap-3 overflow-x-auto px-1 pb-1 [scrollbar-width:none] lg:grid lg:grid-cols-[repeat(auto-fill,minmax(15rem,1fr))] lg:overflow-visible">
          <AccountCard
            active={selected === null}
            onSelect={() => setSelected(null)}
            title={t("accounts.allAccounts")}
            subtitle={t("accounts.total")}
            amounts={totals}
          />
          {list.map((a) => (
            <AccountCard
              key={a.id}
              actions={[
                { label: t("itemMenu.open"), icon: Expand, onSelect: () => setSelected(a.id) },
                { label: t("itemMenu.edit"), icon: Pencil, onSelect: () => setEditing(a) },
                share.action({ kind: "account", id: a.id, name: a.name, spaceId: a.space_id }),
                share.space({ kind: "account", id: a.id, name: a.name, spaceId: a.space_id }),
              ]}
              active={selected === a.id}
              onSelect={() => setSelected(a.id)}
              onEdit={() => setEditing(a)}
              title={a.name}
              spaceId={a.space_id}
              subtitle={[t(`accounts.kinds.${a.kind}`), a.institution].filter(Boolean).join(" · ")}
              amounts={
                a.balance_minor === null || a.balance_minor === undefined
                  ? []
                  : [[a.currency, a.balance_minor]]
              }
              muted={a.archived}
              note={balanceNote(a, t, i18n.language)}
            />
          ))}
        </div>
      )}

      {list.length > 0 && (
        <Transactions accountId={selected} accounts={list} linked={linked} words={words} />
      )}

      {share.dialog}
      <AccountDialog
        account={editing === "new" ? null : editing}
        open={editing !== null}
        currency={main}
        onClose={() => setEditing(null)}
        onDeleted={(id) => selected === id && setSelected(null)}
      />
      <ImportDialog
        open={importing}
        onOpenChange={setImporting}
        accounts={active}
        defaultAccount={selected ?? (active.length === 1 ? (active[0]?.id ?? null) : null)}
      />
    </div>
  );
}

/** When the balance was stated, and what moved since (never added to it). */
function balanceNote(a: Account, t: TFunction, locale: string): string {
  if (a.balance_minor === null || a.balance_minor === undefined) return t("accounts.noBalance");
  const parts = a.balance_as_of
    ? [t("accounts.asOf", { date: formatDate(a.balance_as_of, locale) })]
    : [];
  if (a.since_balance_count > 0)
    parts.push(
      t("accounts.since", {
        count: a.since_balance_count,
        amount: signedMoney(a.since_balance_minor, a.currency, locale),
      }),
    );
  return parts.join(" · ");
}

function AccountCard({
  title,
  subtitle,
  amounts,
  active,
  muted,
  note,
  spaceId,
  actions = [],
  onSelect,
  onEdit,
}: {
  title: string;
  subtitle: string;
  amounts: [string, number][];
  active: boolean;
  muted?: boolean;
  note?: string;
  spaceId?: string | null;
  /** Its context menu. */
  actions?: ItemActions;
  onSelect: () => void;
  onEdit?: () => void;
}) {
  const { t, i18n } = useTranslation();
  return (
    <ItemMenu actions={actions}>
      <div
        className={cn(
          "panel relative min-w-60 shrink-0 snap-start p-(--panel-pad) transition-shadow",
          active ? "ring-2 ring-foreground" : "hover:ring-1 hover:ring-border",
          muted && "opacity-60",
        )}
      >
        <button
          type="button"
          onClick={onSelect}
          className="block w-full text-left"
          aria-pressed={active}
        >
          <span className="flex items-center gap-1.5 pr-8 font-medium">
            <span className="truncate">{title}</span>
            {spaceId && <SpaceMark still spaceId={spaceId} />}
          </span>
          <span className="block truncate text-sm text-muted-foreground">{subtitle || " "}</span>
          <span className="numeral mt-4 block text-2xl tabular-nums">
            {amounts.length === 0
              ? "—"
              : formatMoney(amounts[0]?.[1] ?? 0, amounts[0]?.[0], i18n.language)}
          </span>
          {amounts.slice(1).map(([c, v]) => (
            <span key={c} className="numeral block text-sm tabular-nums text-muted-foreground">
              + {formatMoney(v, c, i18n.language)}
            </span>
          ))}
          {note && <span className="mt-1 block text-xs text-muted-foreground">{note}</span>}
        </button>
        {onEdit && (
          <Button
            variant="ghost"
            size="icon"
            className="absolute top-3 right-3 size-(--control-sm) rounded-full text-muted-foreground"
            aria-label={`${t("accounts.save")}: ${title}`}
            onClick={onEdit}
          >
            <MoreHorizontal />
          </Button>
        )}
      </div>
    </ItemMenu>
  );
}

// ------------------------------------------------------------------ transactions

function Transactions({
  accountId,
  accounts,
  linked,
  words,
}: {
  accountId: string | null;
  accounts: Account[];
  /** The transaction a link asks for, and the words to look for. */
  linked: OpenParam | null;
  words: string;
}) {
  const { t, i18n } = useTranslation();
  const [q, setQ] = useState("");
  const [search, setSearch] = useState("");
  const [onlyUncategorized, setOnlyUncategorized] = useState(false);
  const [limit, setLimit] = useState(100);
  const [open, setOpen] = useState<Transaction | "new" | null>(null);
  const [sorting, setSorting] = useState(false);
  const linkedOne = useTransaction(linked?.id ?? null).data;
  useEffect(() => {
    if (linkedOne) setOpen(linkedOne);
  }, [linkedOne]);
  useEffect(() => {
    if (words) setQ(words);
  }, [words]);
  useEffect(() => {
    const id = setTimeout(() => setSearch(q.trim()), 250);
    return () => clearTimeout(id);
  }, [q]);
  const txs = useTransactions(
    { account_id: accountId ?? undefined, q: search, uncategorized: onlyUncategorized, limit },
    sorting,
  );
  const categories = useCategories().data ?? [];
  const categorize = useCategorize();
  const items = txs.data?.items ?? [];
  const pending = txs.data?.uncategorized ?? 0;
  const accountName = (id: string) => accounts.find((a) => a.id === id)?.name ?? "";

  useEffect(() => {
    if (sorting && pending === 0) setSorting(false);
  }, [sorting, pending]);
  useEffect(() => {
    if (!sorting) return;
    const id = setTimeout(() => setSorting(false), 60_000);
    return () => clearTimeout(id);
  }, [sorting]);

  const groups = useMemo(() => {
    const g: { day: string; items: Transaction[] }[] = [];
    for (const tx of items) {
      const last = g[g.length - 1];
      if (last?.day === tx.booked_on) last.items.push(tx);
      else g.push({ day: tx.booked_on, items: [tx] });
    }
    return g;
  }, [items]);

  return (
    <section className="panel overflow-hidden">
      <div className="flex flex-wrap items-center gap-2 border-b border-border/60 p-4 sm:p-5">
        <h2 className="mr-auto font-medium">{t("accounts.transactions")}</h2>
        {pending > 0 && (
          <Button
            variant={onlyUncategorized ? "default" : "outline"}
            className="h-(--control-sm) rounded-full px-4"
            aria-pressed={onlyUncategorized}
            onClick={() => setOnlyUncategorized((v) => !v)}
          >
            {t("accounts.uncategorized", { count: pending })}
          </Button>
        )}
        {pending > 0 && (
          <Button
            variant="outline"
            className="h-(--control-sm) rounded-full px-4"
            disabled={sorting || categorize.isPending}
            onClick={() =>
              categorize.mutate(undefined, {
                onSuccess: () => {
                  setSorting(true);
                  toast(t("accounts.aiQueued"));
                },
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            {sorting ? <Loader2 className="animate-spin" /> : <Sparkles />}
            {t("accounts.sortWithAi")}
          </Button>
        )}
        <Button
          className="h-(--control-sm) rounded-full px-4"
          variant="outline"
          onClick={() => setOpen("new")}
        >
          <Plus />
          <span className="max-sm:sr-only">{t("accounts.addTransaction")}</span>
        </Button>
        <div className="relative w-full">
          <Search className="pointer-events-none absolute top-1/2 left-4 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            type="search"
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder={t("accounts.search")}
            aria-label={t("accounts.search")}
            className="h-11 rounded-full bg-background/60 pl-10"
          />
        </div>
      </div>

      {txs.isLoading ? (
        <div className="grid gap-3 p-5">
          {[0, 1, 2, 3].map((i) => (
            <Skeleton key={i} className="h-12 rounded-2xl" />
          ))}
        </div>
      ) : items.length === 0 ? (
        <p className="px-6 py-14 text-center text-muted-foreground">
          {search || onlyUncategorized ? t("accounts.noMatches") : t("accounts.noTransactions")}
        </p>
      ) : (
        <div>
          {groups.map((g) => (
            <div key={g.day}>
              <p className="px-5 pt-4 pb-1.5 text-xs font-medium text-muted-foreground sm:px-7">
                {formatDate(g.day, i18n.language)}
              </p>
              <ul>
                {g.items.map((tx) => (
                  <TransactionRow
                    key={tx.id}
                    tx={tx}
                    categories={categories}
                    account={accountId ? null : accountName(tx.account_id)}
                    onOpen={() => setOpen(tx)}
                  />
                ))}
              </ul>
            </div>
          ))}
          {(txs.data?.total ?? 0) > items.length && (
            <div className="p-4 text-center">
              <Button
                variant="ghost"
                className="rounded-full"
                onClick={() => setLimit((l) => l + 100)}
              >
                {t("accounts.loadMore")}
              </Button>
            </div>
          )}
        </div>
      )}

      <TransactionDialog
        tx={open === "new" ? null : open}
        isNew={open === "new"}
        accounts={accounts}
        defaultAccount={accountId}
        categories={categories}
        onClose={() => setOpen(null)}
      />
    </section>
  );
}

export function CategorySelect({
  value,
  categories,
  onChange,
  className,
  id,
  compact,
}: {
  value: string | null;
  categories: Category[];
  onChange: (id: string | null) => void;
  className?: string;
  id?: string;
  compact?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const groups = (["expense", "income", "transfer"] as const).map((k) => ({
    kind: k,
    items: categories
      .filter((c) => c.kind === k)
      .sort((a, b) => categoryName(a, t).localeCompare(categoryName(b, t), i18n.language)),
  }));
  return (
    <Select value={value ?? NONE} onValueChange={(v) => onChange(v === NONE ? null : v)}>
      <SelectTrigger
        id={id}
        className={cn(
          compact &&
            "h-(--control-sm) max-w-44 rounded-full border-transparent bg-secondary px-4 text-xs shadow-none data-[placeholder]:text-muted-foreground",
          compact && !value && "bg-warning/15 text-warning-foreground",
          className,
        )}
        aria-label={t("accounts.category")}
      >
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <SelectItem value={NONE}>{t("accounts.uncategorizedLabel")}</SelectItem>
        {groups.map(
          (g) =>
            g.items.length > 0 && (
              <SelectGroup key={g.kind}>
                <SelectLabel>{t(`categories.groups.${g.kind}`)}</SelectLabel>
                {g.items.map((c) => (
                  <SelectItem key={c.id} value={c.id}>
                    {categoryName(c, t)}
                  </SelectItem>
                ))}
              </SelectGroup>
            ),
        )}
      </SelectContent>
    </Select>
  );
}

function TransactionRow({
  tx,
  categories,
  account,
  onOpen,
}: {
  tx: Transaction;
  categories: Category[];
  account: string | null;
  onOpen: () => void;
}) {
  const { t, i18n } = useTranslation();
  const update = useUpdateTransaction();
  const [sharing, setSharing] = useState(false);
  const name = tx.payee || tx.description;
  const actions = [
    { label: t("accounts.openTransaction"), icon: Pencil, onSelect: onOpen },
    tx.amount_minor < 0 && {
      label: t("planning.shared.withHousehold"),
      icon: Users,
      onSelect: () => setSharing(true),
    },
  ];
  return (
    <ItemMenu actions={actions}>
      <li className="flex items-center gap-3 px-5 py-3.5 transition-colors hover:bg-accent/40 sm:px-7">
        <button type="button" onClick={onOpen} className="min-w-0 flex-1 text-left">
          <span className="flex items-center gap-1.5 truncate font-medium">
            {tx.transfer_id && (
              <ArrowLeftRight
                className="size-3.5 shrink-0 text-muted-foreground"
                aria-label={t("accounts.transfer")}
              />
            )}
            <span className="truncate">{tx.payee || tx.description}</span>
          </span>
          {account && (
            <span className="block truncate text-xs text-muted-foreground">{account}</span>
          )}
        </button>
        <CategorySelect
          compact
          value={tx.category_id ?? null}
          categories={categories}
          className="max-sm:hidden"
          onChange={(category_id) =>
            update.mutate(
              { id: tx.id, category_id },
              { onError: (e) => toast.error(errorMessage(e, t)) },
            )
          }
        />
        <span
          className={cn(
            "numeral w-28 shrink-0 text-right tabular-nums",
            tx.amount_minor > 0 && "text-foreground",
            tx.amount_minor < 0 && "text-foreground/85",
          )}
        >
          {signedMoney(tx.amount_minor, tx.currency, i18n.language)}
        </span>
        <ItemMenuButton
          actions={actions}
          label={t("accounts.transactionActions", { name })}
          className="size-(--control-sm)"
        />
        {sharing && <SharedExpenseDialog tx={tx} onClose={() => setSharing(false)} />}
      </li>
    </ItemMenu>
  );
}

function TransactionDialog({
  tx,
  isNew,
  accounts,
  defaultAccount,
  categories,
  onClose,
}: {
  tx: Transaction | null;
  isNew: boolean;
  accounts: Account[];
  defaultAccount: string | null;
  categories: Category[];
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const create = useCreateTransaction();
  const update = useUpdateTransaction();
  const del = useDeleteTransaction();
  const [f, setF] = useState({
    account: "",
    date: "",
    amount: "",
    payee: "",
    category: null as string | null,
    notes: "",
    remember: false,
  });
  useEffect(() => {
    if (!tx && !isNew) return;
    const currency = tx?.currency ?? accounts[0]?.currency ?? "CHF";
    setF({
      account: tx?.account_id ?? defaultAccount ?? accounts[0]?.id ?? "",
      date: tx?.booked_on ?? isoDay(),
      amount: tx ? toMajor(tx.amount_minor, currency) : "",
      payee: tx?.payee ?? "",
      category: tx?.category_id ?? null,
      notes: tx?.notes ?? "",
      remember: false,
    });
  }, [tx, isNew, accounts, defaultAccount]);

  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const account = accounts.find((a) => a.id === f.account);
  const changedCategory = tx && f.category !== (tx.category_id ?? null);

  const submit = () => {
    const currency = account?.currency ?? "CHF";
    const negative = f.amount.trim().startsWith("-") || f.amount.trim().startsWith("−");
    const minor = parseMoney(f.amount.replace(/^[-−]/, ""), currency);
    if (minor === null) {
      toast.error(t("validation.required"));
      return;
    }
    const amount_minor = negative ? -minor : minor;
    if (tx) {
      update.mutate(
        {
          id: tx.id,
          booked_on: f.date,
          amount_minor,
          payee: f.payee,
          notes: f.notes,
          ...(changedCategory
            ? { category_id: f.category, remember: f.remember && !!f.category }
            : {}),
        },
        { onSuccess: onClose, onError },
      );
    } else {
      if (!f.account || !f.payee.trim()) {
        toast.error(t("validation.required"));
        return;
      }
      create.mutate(
        {
          account_id: f.account,
          booked_on: f.date,
          amount_minor,
          payee: f.payee,
          category_id: f.category,
          notes: f.notes,
        },
        { onSuccess: onClose, onError },
      );
    }
  };

  return (
    <Dialog open={!!tx || isNew} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="lg">
        <DialogHeader>
          <DialogTitle className="pr-8 text-xl leading-tight font-medium">
            {tx ? tx.payee || tx.description : t("accounts.addTransaction")}
          </DialogTitle>
          {tx && (
            <DialogDescription className="text-foreground">
              <span className="numeral text-3xl tabular-nums">
                {signedMoney(tx.amount_minor, tx.currency, i18n.language)}
              </span>
              <span className="mt-1 block text-sm text-muted-foreground">
                {formatDate(tx.booked_on, i18n.language)} ·{" "}
                {accounts.find((a) => a.id === tx.account_id)?.name}
              </span>
            </DialogDescription>
          )}
        </DialogHeader>
        <DialogBody>
          <form
            id={`${ids}-form`}
            className="grid gap-4"
            onSubmit={(e) => {
              e.preventDefault();
              submit();
            }}
          >
            {tx?.description && (
              <div className="rounded-2xl bg-secondary/70 p-3">
                <p className="text-xs text-muted-foreground">{t("accounts.description")}</p>
                <p className="mt-0.5 font-mono text-xs break-words">{tx.description}</p>
              </div>
            )}
            {tx?.transfer_id && (
              <p className="flex items-center gap-2 text-sm text-muted-foreground">
                <ArrowLeftRight className="size-4" /> {t("accounts.transfer")}
              </p>
            )}
            {isNew && (
              <div className="grid gap-2">
                <Label htmlFor={`${ids}-acc`}>{t("money.section.accounts")}</Label>
                <Select value={f.account} onValueChange={(v) => setF({ ...f, account: v })}>
                  <SelectTrigger id={`${ids}-acc`} className="w-full min-w-0">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {accounts.map((a) => (
                      <SelectItem key={a.id} value={a.id}>
                        {a.name}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
            )}
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-payee`}>{t("accounts.payee")}</Label>
              <Input
                id={`${ids}-payee`}
                value={f.payee}
                onChange={(e) => setF({ ...f, payee: e.target.value })}
                className="h-11 rounded-xl"
              />
            </div>
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-cat`}>{t("accounts.category")}</Label>
              <CategorySelect
                id={`${ids}-cat`}
                value={f.category}
                categories={categories}
                className="w-full"
                onChange={(category) => setF({ ...f, category })}
              />
              {tx?.categorized_by && !changedCategory && (
                <p className="text-xs text-muted-foreground">
                  {t(`accounts.by.${tx.categorized_by}`)}
                </p>
              )}
              {changedCategory && f.category && (f.payee || tx?.payee) && (
                <Label
                  variant="choice"
                  className="mt-1 flex items-center gap-2 text-sm font-normal"
                >
                  <Checkbox
                    checked={f.remember}
                    onCheckedChange={(v) => setF({ ...f, remember: v === true })}
                  />
                  {t("accounts.remember", { payee: f.payee || tx?.payee })}
                </Label>
              )}
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div className="grid gap-2">
                <Label htmlFor={`${ids}-date`}>{t("accounts.date")}</Label>
                <Input
                  id={`${ids}-date`}
                  type="date"
                  value={f.date}
                  onChange={(e) => setF({ ...f, date: e.target.value })}
                  className="h-11 rounded-xl"
                />
              </div>
              <div className="grid content-start gap-2">
                <Label htmlFor={`${ids}-amount`}>{t("accounts.amount")}</Label>
                <Input
                  id={`${ids}-amount`}
                  inputMode="decimal"
                  value={f.amount}
                  placeholder="-0.00"
                  onChange={(e) => setF({ ...f, amount: e.target.value })}
                  className="h-11 rounded-xl"
                />
              </div>
            </div>
            <p className="-mt-2 text-xs text-muted-foreground">{t("accounts.amountHint")}</p>
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-notes`}>{t("accounts.notes")}</Label>
              <Textarea
                id={`${ids}-notes`}
                value={f.notes}
                onChange={(e) => setF({ ...f, notes: e.target.value })}
                className="min-h-16 rounded-xl"
              />
            </div>
            {tx && <SourceDocumentLink target="expense" id={tx.id} />}
          </form>
        </DialogBody>
        <DialogActions>
          {tx && (
            <Button
              type="button"
              variant="ghost"
              className="mr-auto h-11 rounded-full px-4 text-destructive hover:text-destructive"
              onClick={() => del.mutate(tx.id, { onSuccess: onClose, onError })}
            >
              <Trash2 />
              <span className="max-sm:sr-only">{t("invoices.delete")}</span>
            </Button>
          )}
          <Button
            type="submit"
            form={`${ids}-form`}
            className="h-11 rounded-full px-6"
            disabled={create.isPending || update.isPending}
          >
            {(create.isPending || update.isPending) && <Loader2 className="animate-spin" />}
            {t("accounts.save")}
          </Button>
        </DialogActions>
      </DialogContent>
    </Dialog>
  );
}

// ------------------------------------------------------------------ accounts

function AccountDialog({
  account,
  open,
  currency,
  onClose,
  onDeleted,
}: {
  account: Account | null;
  open: boolean;
  currency: string;
  onClose: () => void;
  onDeleted: (id: string) => void;
}) {
  const { t } = useTranslation();
  const spaceWord = useSpaceWord();
  const ids = useId();
  const create = useCreateAccount();
  const update = useUpdateAccount();
  const del = useDeleteAccount();
  const defaultSpace = useDefaultSpace();
  const [confirm, setConfirm] = useState(false);
  const [f, setF] = useState({
    name: "",
    kind: "checking" as AccountKind,
    institution: "",
    iban: "",
    currency,
    balance: "",
    space: "mine" as Space,
  });
  useEffect(() => {
    if (!open) return;
    setF({
      name: account?.name ?? "",
      kind: (account?.kind as AccountKind) ?? "checking",
      institution: account?.institution ?? "",
      iban: account?.iban ?? "",
      currency: account?.currency ?? currency,
      balance: "",
      space: account ? spaceWord(account.space_id) : defaultSpace,
    });
  }, [account, open, currency, spaceWord, defaultSpace]);

  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const submit = () => {
    if (!f.name.trim()) {
      toast.error(t("validation.required"));
      return;
    }
    const body = {
      name: f.name,
      kind: f.kind,
      institution: f.institution,
      iban: f.iban,
      space: f.space,
    };
    if (account) update.mutate({ id: account.id, ...body }, { onSuccess: onClose, onError });
    else
      create.mutate(
        { ...body, currency: f.currency, balance_minor: signedAmount(f.balance, f.currency) },
        { onSuccess: onClose, onError },
      );
  };
  const field = (key: keyof typeof f, label: string, props: React.ComponentProps<"input"> = {}) => (
    <div className="grid content-start gap-2">
      <Label htmlFor={`${ids}-${key}`}>{label}</Label>
      <Input
        id={`${ids}-${key}`}
        value={f[key]}
        onChange={(e) => setF({ ...f, [key]: e.target.value })}
        className="h-11 rounded-xl"
        {...props}
      />
    </div>
  );

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="lg">
        <DialogHeader>
          <DialogTitle className="pr-8 text-xl leading-tight font-medium">
            {account ? account.name : t("accounts.new")}
          </DialogTitle>
          <DialogDescription className="sr-only">{t("accounts.new")}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          <form
            id={`${ids}-form`}
            className="grid grid-cols-2 gap-4"
            onSubmit={(e) => {
              e.preventDefault();
              submit();
            }}
          >
            <div className="col-span-2">
              {field("name", t("accounts.name"), { autoFocus: !account })}
            </div>
            <div className="grid content-start gap-2">
              <Label htmlFor={`${ids}-kind`}>{t("accounts.kind")}</Label>
              <Select value={f.kind} onValueChange={(v) => setF({ ...f, kind: v as AccountKind })}>
                <SelectTrigger id={`${ids}-kind`} className="w-full min-w-0">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {accountKinds.map((k) => (
                    <SelectItem key={k} value={k}>
                      {t(`accounts.kinds.${k}`)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            {field("institution", t("accounts.institution"))}
            <div className="col-span-2">
              {field("iban", t("accounts.iban"), {
                className: "h-11 rounded-xl font-mono text-sm",
              })}
            </div>
            {!account &&
              field("balance", t("accounts.currentBalance"), {
                inputMode: "decimal",
                placeholder: "0.00",
              })}
            {field("currency", t("accounts.currency"), {
              maxLength: 3,
              disabled: !!account,
              className: "h-11 rounded-xl uppercase",
            })}
            {!account && (
              <p className="col-span-2 -mt-2 text-xs text-muted-foreground">
                {t("accounts.balanceHint")}
              </p>
            )}
            <SpacePicker
              className="col-span-2"
              value={f.space}
              onChange={(space) => setF({ ...f, space })}
            />
          </form>
          {account && <Balances account={account} />}
        </DialogBody>
        <DialogActions>
          {account && (
            <Button
              type="button"
              variant="ghost"
              className="mr-auto h-11 rounded-full px-4 text-destructive hover:text-destructive"
              onClick={() => setConfirm(true)}
            >
              <Trash2 />
              <span className="max-sm:sr-only">{t("accounts.delete")}</span>
            </Button>
          )}

          {account && (
            <Button
              type="button"
              variant="outline"
              className="h-11 rounded-full px-5"
              onClick={() =>
                update.mutate(
                  { id: account.id, archived: !account.archived },
                  { onSuccess: onClose, onError },
                )
              }
            >
              {account.archived ? t("accounts.unarchive") : t("accounts.archive")}
            </Button>
          )}
          <Button
            type="submit"
            form={`${ids}-form`}
            className="h-11 rounded-full px-6"
            disabled={create.isPending || update.isPending}
          >
            {(create.isPending || update.isPending) && <Loader2 className="animate-spin" />}
            {account ? t("accounts.save") : t("accounts.create")}
          </Button>
        </DialogActions>
        <Dialog open={confirm} onOpenChange={setConfirm}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>{t("accounts.delete")}</DialogTitle>
              <DialogDescription>
                {t("accounts.deleteConfirm", {
                  name: account?.name,
                  count: account?.transaction_count ?? 0,
                })}
              </DialogDescription>
            </DialogHeader>
            <DialogFooter>
              <Button variant="ghost" className="rounded-full" onClick={() => setConfirm(false)}>
                {t("docs.cancel")}
              </Button>
              <Button
                variant="destructive"
                className="rounded-full"
                onClick={() =>
                  account &&
                  del.mutate(account.id, {
                    onSuccess: () => {
                      setConfirm(false);
                      onDeleted(account.id);
                      onClose();
                    },
                    onError,
                  })
                }
              >
                {t("accounts.delete")}
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      </DialogContent>
    </Dialog>
  );
}

/** "-12.50" → -1250; empty or unreadable → undefined. */
function signedAmount(text: string, currency: string): number | undefined {
  const negative = text.trim().startsWith("-");
  const v = parseMoney(text.trim().replace(/^-/, ""), currency);
  if (v === null || v === undefined) return undefined;
  return negative ? -v : v;
}

/** The balances recorded for an account, and entering one by hand. */
function Balances({ account }: { account: Account }) {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const balances = useAccountBalances(account.id).data ?? [];
  const add = useAddBalance();
  const del = useDeleteBalance();
  const [amount, setAmount] = useState("");
  const [day, setDay] = useState(isoDay());
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const submit = () => {
    const balance = signedAmount(amount, account.currency);
    if (balance === undefined) {
      toast.error(t("validation.required"));
      return;
    }
    add.mutate(
      { accountId: account.id, balance_minor: balance, as_of: day },
      { onSuccess: () => setAmount(""), onError },
    );
  };
  return (
    <section className="grid gap-3 border-t border-border/60 pt-6">
      <div>
        <h3 className="font-medium">{t("accounts.balances")}</h3>
        <p className="text-sm text-muted-foreground">{t("accounts.balancesHint")}</p>
      </div>
      <form
        className="grid grid-cols-2 items-end gap-2 max-sm:[&>button]:col-span-2 sm:grid-cols-[minmax(0,1fr)_auto_auto]"
        onSubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        <div className="grid gap-2">
          <Label htmlFor={`${ids}-amount`}>{t("accounts.balance")}</Label>
          <Input
            id={`${ids}-amount`}
            inputMode="decimal"
            placeholder="0.00"
            value={amount}
            onChange={(e) => setAmount(e.target.value)}
            className="h-11 rounded-xl"
          />
        </div>
        <div className="grid gap-2">
          <Label htmlFor={`${ids}-day`}>{t("accounts.balanceDate")}</Label>
          <Input
            id={`${ids}-day`}
            type="date"
            value={day}
            max={isoDay()}
            onChange={(e) => setDay(e.target.value)}
            className="h-11 rounded-xl"
          />
        </div>
        <Button type="submit" className="h-11 rounded-full px-5" disabled={add.isPending}>
          {add.isPending ? <Loader2 className="animate-spin" /> : <Plus />}
          {t("accounts.addBalance")}
        </Button>
      </form>
      {balances.length > 0 && (
        <ul className="-mx-2 grid grid-cols-[minmax(0,1fr)]" aria-label={t("accounts.balances")}>
          {balances.slice(0, 12).map((b) => (
            <li key={b.id} className="flex items-center gap-3 rounded-row px-2 py-2">
              <span className="min-w-0 flex-1">
                <span className="block text-sm">{formatDate(b.as_of, i18n.language)}</span>
                <span className="block text-xs text-muted-foreground">
                  {t(`accounts.balanceSource.${b.source}`)}
                </span>
              </span>
              <span className="numeral tabular-nums">
                {formatMoney(b.balance_minor, account.currency, i18n.language)}
              </span>
              <Button
                variant="ghost"
                size="icon"
                className="size-(--control-sm) rounded-full text-muted-foreground"
                aria-label={t("accounts.deleteBalance")}
                onClick={() => del.mutate({ accountId: account.id, id: b.id }, { onError })}
              >
                <Trash2 />
              </Button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function ImportDialog({
  open,
  onOpenChange,
  accounts,
  defaultAccount,
}: {
  open: boolean;
  onOpenChange: (o: boolean) => void;
  accounts: Account[];
  defaultAccount: string | null;
}) {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const fileRef = useRef<HTMLInputElement>(null);
  const importer = useImportStatement();
  const [account, setAccount] = useState<string>("");
  useEffect(() => {
    if (open) setAccount(defaultAccount ?? accounts[0]?.id ?? "");
  }, [open, defaultAccount, accounts]);

  const onFile = (file: File | undefined) => {
    if (!file || !account) return;
    importer.mutate(
      { accountId: account, file, filename: file.name },
      {
        onSuccess: (r) => {
          toast.success(
            t("accounts.imported", { imported: r.imported, duplicates: r.duplicates }),
            {
              description:
                [
                  r.balance &&
                    t("accounts.importedBalance", {
                      amount: formatMoney(
                        r.balance.balance_minor,
                        accounts.find((a) => a.id === account)?.currency,
                        i18n.language,
                      ),
                      date: formatDate(r.balance.as_of, i18n.language),
                    }),
                  r.ai_queued && t("accounts.importedAi"),
                ]
                  .filter(Boolean)
                  .join(" ") || undefined,
            },
          );
          onOpenChange(false);
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("accounts.import")}</DialogTitle>
          <DialogDescription>{t("accounts.importHint")}</DialogDescription>
        </DialogHeader>
        <div className="grid gap-2">
          <Label htmlFor={`${ids}-acc`}>{t("money.section.accounts")}</Label>
          <Select value={account} onValueChange={setAccount}>
            <SelectTrigger id={`${ids}-acc`} className="w-full min-w-0">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {accounts.map((a) => (
                <SelectItem key={a.id} value={a.id}>
                  {a.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <input
          ref={fileRef}
          type="file"
          accept=".csv,.xml,.ofx,.qfx,.txt,.pdf,text/csv,application/xml,text/xml,application/pdf"
          className="hidden"
          onChange={(e) => {
            onFile(e.target.files?.[0]);
            e.target.value = "";
          }}
        />
        <DialogFooter>
          <Button
            className="h-11 rounded-full px-5"
            disabled={!account || importer.isPending}
            onClick={() => fileRef.current?.click()}
          >
            {importer.isPending ? <Loader2 className="animate-spin" /> : <FileDown />}
            {t("accounts.import")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
