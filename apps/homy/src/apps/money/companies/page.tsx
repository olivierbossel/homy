import {
  categoryName,
  formatDate,
  formatMoney,
  type Merchant,
  useCategories,
  useMerchant,
  useMerchants,
  useMergeMerchant,
  useRecentItem,
  useUpdateMerchant,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { Building2, Combine, FileText, Search } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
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
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { CategorySelect } from "../accounts/page";
import { MoneyHeader } from "../header";

/** The companies the household pays: what each costs, and everything linked to it. */
export function CompaniesPage() {
  const { t, i18n } = useTranslation();
  const [q, setQ] = useState("");
  const searchField = useRef<HTMLInputElement>(null);
  const list = useMerchants(q.trim());
  const categories = useCategories().data ?? [];
  const [open, setOpen] = useState<string>();
  const linked = useOpenParam("/money/companies", undefined, undefined, { q: setQ });
  useEffect(() => {
    if (linked) setOpen(linked.id);
  }, [linked]);
  const [merging, setMerging] = useState<Merchant>();
  const items = list.data ?? [];

  return (
    <div className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <MoneyHeader
        search={{ value: q, onChange: setQ, label: t("companies.search"), field: searchField }}
      />
      <div className="relative">
        <Search className="pointer-events-none absolute top-1/2 left-4 size-4 -translate-y-1/2 text-muted-foreground" />
        <Input
          ref={searchField}
          type="search"
          value={q}
          onChange={(e) => setQ(e.target.value)}
          placeholder={t("companies.search")}
          aria-label={t("companies.search")}
          className="h-11 rounded-full pl-10"
        />
      </div>
      <section className="panel p-2 sm:p-3">
        {list.isPending ? (
          <div className="grid gap-2 p-2">
            <Skeleton className="h-12 rounded-row" />
            <Skeleton className="h-12 rounded-row" />
          </div>
        ) : items.length === 0 ? (
          <div className="grid justify-items-center gap-2 px-6 py-12 text-center">
            <span className="tile size-12 [&_svg]:size-5" style={tileStyle("money")}>
              <Building2 strokeWidth={1.75} />
            </span>
            <p className="font-medium">{q ? t("companies.noMatch") : t("companies.empty")}</p>
            {!q && (
              <p className="max-w-sm text-sm text-muted-foreground">{t("companies.emptyHint")}</p>
            )}
          </div>
        ) : (
          <ul className="grid">
            {items.map((m) => {
              const cat = categories.find((c) => c.id === m.category_id);
              const actions: ItemActions = [
                { label: t("companies.open"), icon: Building2, onSelect: () => setOpen(m.id) },
                items.length > 1 && {
                  label: t("companies.merge"),
                  icon: Combine,
                  onSelect: () => setMerging(m),
                },
              ];
              return (
                <li key={m.id} data-testid="company">
                  <ItemMenu actions={actions}>
                    <div className="flex items-center gap-1 rounded-row pr-2 transition hover:bg-accent/60">
                      <button
                        type="button"
                        onClick={() => setOpen(m.id)}
                        className="flex min-w-0 flex-1 items-center gap-3 px-3 py-3 text-left"
                      >
                        <span className="grid size-10 shrink-0 place-items-center rounded-full bg-secondary text-sm font-medium">
                          {m.name.slice(0, 1).toUpperCase()}
                        </span>
                        <span className="grid min-w-0 flex-1">
                          <span className="truncate font-medium">{m.name}</span>
                          <span className="truncate text-sm text-muted-foreground">
                            {[
                              cat ? categoryName(cat, t) : t("companies.noCategory"),
                              m.transactions > 0 &&
                                t("companies.payments", { count: m.transactions }),
                              m.bills > 0 && t("companies.bills", { count: m.bills }),
                            ]
                              .filter(Boolean)
                              .join(" · ")}
                          </span>
                        </span>
                        {m.spent_minor > 0 && (
                          <span className="numeral shrink-0 tabular-nums">
                            {formatMoney(m.spent_minor, m.currency, i18n.language)}
                          </span>
                        )}
                      </button>
                      <ItemMenuButton
                        actions={actions}
                        label={t("itemMenu.actions", { name: m.name })}
                        className="size-(--control-sm) text-muted-foreground"
                      />
                    </div>
                  </ItemMenu>
                </li>
              );
            })}
          </ul>
        )}
      </section>
      <CompanySheet id={open} onClose={() => setOpen(undefined)} onMerge={(m) => setMerging(m)} />
      <MergeDialog
        key={merging?.id}
        from={merging}
        others={items.filter((m) => m.id !== merging?.id)}
        onClose={() => setMerging(undefined)}
        onMerged={(into) => setOpen((cur) => (cur ? into : cur))}
      />
    </div>
  );
}

function CompanySheet({
  id,
  onClose,
  onMerge,
}: {
  id?: string;
  onClose: () => void;
  onMerge: (m: Merchant) => void;
}) {
  const { t, i18n } = useTranslation();
  const detail = useMerchant(id);
  const shown = id ? detail.data?.merchant : undefined;
  useRecentItem(shown && { kind: "company", id: shown.id, title: shown.name });
  const categories = useCategories().data ?? [];
  const update = useUpdateMerchant();
  const [name, setName] = useState("");
  const nameId = useId();
  const catId = useId();
  const d = detail.data;
  useEffect(() => setName(d?.merchant.name ?? ""), [d?.merchant.name]);
  const max = Math.max(1, ...(d?.months.map((m) => m.spent_minor) ?? [1]));
  const save = (body: { name?: string; category_id?: string | null }) =>
    id &&
    update.mutate(
      { id, ...body },
      {
        onSuccess: () => toast.success(t("companies.saved")),
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );

  return (
    <Sheet open={!!id} onOpenChange={(o) => !o && onClose()}>
      <SheetContent size="xl" className="gap-0 overflow-y-auto">
        <SheetHeader className="pb-4">
          <SheetTitle className="pr-10 text-xl font-medium">{d?.merchant.name ?? "…"}</SheetTitle>
          <SheetDescription>
            {d && d.merchant.spent_minor > 0
              ? t("companies.spentYear", {
                  amount: formatMoney(d.merchant.spent_minor, d.merchant.currency, i18n.language),
                })
              : t("companies.nothingSpent")}
          </SheetDescription>
        </SheetHeader>
        {!d ? (
          <div className="grid gap-3 p-6">
            <Skeleton className="h-24 rounded-xl" />
            <Skeleton className="h-40 rounded-xl" />
          </div>
        ) : (
          <div className="grid gap-6 p-6">
            {d.merchant.spent_minor > 0 && (
              <figure className="grid gap-2">
                <div
                  className="flex h-24 items-end gap-1"
                  role="img"
                  aria-label={t("companies.byMonth")}
                >
                  {d.months.map((m) => (
                    <div
                      key={m.month}
                      title={`${formatDate(m.month, i18n.language, { month: "short", year: "numeric" })}: ${formatMoney(m.spent_minor, d.merchant.currency, i18n.language)}`}
                      className="flex-1 rounded-t bg-primary/70"
                      style={{ height: `${Math.max(2, (m.spent_minor / max) * 100)}%` }}
                    />
                  ))}
                </div>
                <figcaption className="flex justify-between text-xs text-muted-foreground">
                  <span>
                    {formatDate(d.months[0]?.month ?? "", i18n.language, { month: "short" })}
                  </span>
                  <span>
                    {formatDate(d.months.at(-1)?.month ?? "", i18n.language, { month: "short" })}
                  </span>
                </figcaption>
              </figure>
            )}

            <div className="grid gap-4 sm:grid-cols-2">
              <div className="grid gap-1.5">
                <Label htmlFor={nameId}>{t("companies.name")}</Label>
                <Input
                  id={nameId}
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  onBlur={() => name.trim() && name !== d.merchant.name && save({ name })}
                />
              </div>
              <div className="grid gap-1.5">
                <Label htmlFor={catId}>{t("companies.category")}</Label>
                <CategorySelect
                  id={catId}
                  value={d.merchant.category_id ?? null}
                  categories={categories}
                  onChange={(c) => save({ category_id: c })}
                />
                <p className="text-xs text-muted-foreground">{t("companies.categoryHint")}</p>
              </div>
            </div>

            {d.bills.length > 0 && (
              <Part title={t("companies.billsTitle")}>
                {d.bills.map((b) => (
                  <Row
                    key={b.id}
                    primary={formatMoney(b.amount_minor, b.currency, i18n.language)}
                    secondary={
                      b.status === "paid"
                        ? b.paid_by === "auto"
                          ? t("companies.paidAuto", {
                              date: formatDate(b.paid_on ?? "", i18n.language),
                            })
                          : t("companies.paid", {
                              date: formatDate(b.paid_on ?? "", i18n.language),
                            })
                        : b.due_date
                          ? t("companies.due", { date: formatDate(b.due_date, i18n.language) })
                          : t("invoices.open")
                    }
                    to="/money/bills"
                    search={{ open: b.id }}
                  />
                ))}
              </Part>
            )}

            {d.subscriptions.length > 0 && (
              <Part title={t("companies.recurringTitle")}>
                {d.subscriptions.map((s) => (
                  <Row
                    key={s.id}
                    primary={s.name}
                    secondary={formatMoney(s.amount_minor, s.currency, i18n.language)}
                    to="/money/recurring"
                  />
                ))}
              </Part>
            )}

            {d.transactions.length > 0 && (
              <Part title={t("companies.paymentsTitle")}>
                {d.transactions.map((tx) => (
                  <li
                    key={tx.id}
                    className="flex items-baseline justify-between gap-3 py-2 text-sm"
                  >
                    <span className="min-w-0">
                      <span className="block truncate">{tx.payee}</span>
                      <span className="text-muted-foreground">
                        {formatDate(tx.booked_on, i18n.language)} · {tx.account_name}
                      </span>
                    </span>
                    <span className="numeral shrink-0 tabular-nums">
                      {formatMoney(tx.amount_minor, tx.currency, i18n.language)}
                    </span>
                  </li>
                ))}
              </Part>
            )}

            {d.documents.length > 0 && (
              <Part title={t("companies.documentsTitle")}>
                {d.documents.map((doc) => (
                  <li key={doc.id}>
                    <Link
                      to="/documents"
                      search={{ open: doc.id } as never}
                      className="flex items-center gap-2 py-2 text-sm hover:underline"
                    >
                      <FileText className="size-4 shrink-0 text-muted-foreground" />
                      <span className="truncate">{doc.title}</span>
                      {doc.doc_date && (
                        <span className="ml-auto shrink-0 text-muted-foreground">
                          {formatDate(doc.doc_date, i18n.language)}
                        </span>
                      )}
                    </Link>
                  </li>
                ))}
              </Part>
            )}

            <Button
              variant="outline"
              className="w-fit rounded-full"
              onClick={() => onMerge(d.merchant)}
            >
              <Combine />
              {t("companies.merge")}
            </Button>
          </div>
        )}
      </SheetContent>
    </Sheet>
  );
}

function Part({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className="grid gap-1">
      <h3 className="text-sm font-medium text-muted-foreground">{title}</h3>
      <ul className="divide-y">{children}</ul>
    </section>
  );
}

function Row({
  primary,
  secondary,
  to,
  search,
}: {
  primary: string;
  secondary: string;
  to: string;
  search?: Record<string, string>;
}) {
  return (
    <li>
      <Link
        to={to}
        search={search as never}
        className="flex items-baseline justify-between gap-3 py-2 text-sm hover:underline"
      >
        <span className="truncate">{primary}</span>
        <span className="shrink-0 text-muted-foreground">{secondary}</span>
      </Link>
    </li>
  );
}

function MergeDialog({
  from,
  others,
  onClose,
  onMerged,
}: {
  from?: Merchant;
  others: Merchant[];
  onClose: () => void;
  onMerged: (into: string) => void;
}) {
  const { t } = useTranslation();
  const merge = useMergeMerchant();
  const [into, setInto] = useState<string>();
  const selectId = useId();
  return (
    <Dialog open={!!from} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("companies.mergeTitle", { name: from?.name ?? "" })}</DialogTitle>
          <DialogDescription>{t("companies.mergeHint")}</DialogDescription>
        </DialogHeader>
        <div className="grid gap-1.5">
          <Label htmlFor={selectId}>{t("companies.mergeInto")}</Label>
          <Select value={into} onValueChange={setInto}>
            <SelectTrigger id={selectId}>
              <SelectValue placeholder={t("companies.pick")} />
            </SelectTrigger>
            <SelectContent>
              {others.map((m) => (
                <SelectItem key={m.id} value={m.id}>
                  {m.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
        <DialogFooter>
          <Button variant="ghost" onClick={onClose}>
            {t("companies.cancel")}
          </Button>
          <Button
            disabled={!into || merge.isPending}
            onClick={() =>
              from &&
              into &&
              merge.mutate(
                { id: from.id, into },
                {
                  onSuccess: (m) => {
                    toast.success(t("companies.merged", { name: m.name }));
                    onMerged(m.id);
                    onClose();
                  },
                  onError: (e) => toast.error(errorMessage(e, t)),
                },
              )
            }
          >
            {t("companies.mergeAction")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
