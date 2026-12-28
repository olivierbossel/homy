import {
  currencyDigits,
  daysUntil,
  formatDate,
  formatMoney,
  formatRelativeDays,
  type Invoice,
  type InvoiceStatus,
  parseMoney,
  type Space,
  useCreateInvoice,
  useCurrentHousehold,
  useDefaultSpace,
  useDeleteInvoice,
  useDocumentFile,
  useInvoice,
  useInvoiceSummary,
  useInvoices,
  usePayInvoice,
  useRecentItem,
  useReopenInvoice,
  useUpdateInvoice,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import type { TFunction } from "i18next";
import {
  Check,
  Copy,
  Expand,
  FileText,
  Loader2,
  Plus,
  Receipt,
  RotateCcw,
  Search,
  Trash2,
} from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { canPreview, FilePreview } from "@/components/file-preview";
import { ItemMenu } from "@/components/item-menu";
import { SpaceMark, SpacePicker, useShareAction } from "@/components/spaces";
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
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { cn } from "@/lib/utils";
import { MoneyHeader } from "../header";

/** "Due in 3 days" / "Overdue · 2 days ago" / "Paid 3 Dec 2026". */
export function dueLabel(inv: Invoice, t: TFunction, locale: string) {
  if (inv.status === "paid" && inv.paid_on)
    return {
      text: t(inv.paid_by === "auto" ? "invoices.paidAuto" : "invoices.paidOn", {
        date: formatDate(inv.paid_on, locale),
      }),
      tone: "muted",
    };
  if (!inv.due_date) return { text: t("invoices.noDueDate"), tone: "muted" };
  const d = daysUntil(inv.due_date);
  if (inv.status === "open" && d < 0)
    return {
      text: t("invoices.overdueBy", { when: formatRelativeDays(d, locale) }),
      tone: "overdue",
    };
  return {
    text: t("invoices.dueIn", { when: formatRelativeDays(d, locale) }),
    tone: inv.status === "open" && d <= 7 ? "soon" : "muted",
  };
}

const toneClass: Record<string, string> = {
  overdue: "text-destructive",
  soon: "text-foreground",
  muted: "text-muted-foreground",
};

export function InvoicesPage() {
  const share = useShareAction();
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<InvoiceStatus>("open");
  const [q, setQ] = useState("");
  const [search, setSearch] = useState("");
  const [open, setOpen] = useState<Invoice | "new" | null>(null);
  // A link asks for a bill: open it once loaded.
  const linked = useOpenParam(
    "/money/bills",
    undefined,
    { new: () => setOpen("new") },
    {
      // Among all bills: the one looked for may be paid.
      q: (words) => {
        setStatus("all");
        setQ(words);
      },
    },
  );
  const linkedBill = useInvoice(linked?.id ?? null).data;
  useEffect(() => {
    if (linkedBill) setOpen(linkedBill);
  }, [linkedBill]);
  useEffect(() => {
    const id = setTimeout(() => setSearch(q.trim()), 250);
    return () => clearTimeout(id);
  }, [q]);
  const list = useInvoices(status, search);
  const summary = useInvoiceSummary().data;
  const pay = usePayInvoice();
  const household = useCurrentHousehold();
  const mainCurrency = household?.currency ?? "CHF";
  const totals = Object.entries(summary?.open_total ?? {}).sort(([a], [b]) =>
    a === mainCurrency ? -1 : b === mainCurrency ? 1 : a.localeCompare(b),
  );
  const items = list.data?.items ?? [];

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <MoneyHeader
        main={{
          label: t("invoices.new"),
          shortLabel: t("money.addShort"),
          icon: Plus,
          onSelect: () => setOpen("new"),
        }}
      />

      <section className="panel flex flex-wrap items-end justify-between gap-6 p-(--panel-pad)">
        <div className="flex items-center gap-4">
          <span className="tile size-12 [&_svg]:size-5" style={tileStyle("invoices")}>
            <Receipt strokeWidth={1.75} />
          </span>
          <div>
            <p className="text-sm text-muted-foreground">{t("invoices.toPay")}</p>
            {summary ? (
              <p className="numeral text-4xl tabular-nums sm:text-5xl">
                {totals.length
                  ? formatMoney(totals[0]?.[1] ?? 0, totals[0]?.[0], i18n.language)
                  : formatMoney(0, mainCurrency, i18n.language)}
              </p>
            ) : (
              <Skeleton className="mt-1 h-12 w-48 rounded-xl" />
            )}
            {totals.slice(1).map(([c, v]) => (
              <p key={c} className="numeral text-lg tabular-nums text-muted-foreground">
                + {formatMoney(v, c, i18n.language)}
              </p>
            ))}
          </div>
        </div>
        {summary && (
          <div className="flex flex-wrap gap-2 text-sm">
            {summary.overdue > 0 && (
              <span className="rounded-full bg-destructive/10 px-3 py-1.5 text-destructive">
                {t("invoices.overdue", { count: summary.overdue })}
              </span>
            )}
            {summary.due_soon > 0 && (
              <span className="rounded-full bg-secondary px-3 py-1.5">
                {t("invoices.dueSoon", { count: summary.due_soon })}
              </span>
            )}
            {summary.overdue === 0 && summary.due_soon === 0 && (
              <span className="text-muted-foreground">{t("invoices.nothingDue")}</span>
            )}
          </div>
        )}
      </section>

      <div className="flex flex-wrap items-center gap-3">
        <Tabs value={status} onValueChange={(v) => setStatus(v as InvoiceStatus)}>
          <TabsList className="rounded-full bg-secondary p-1 ring-1 ring-border">
            {(["open", "paid", "all"] as const).map((s) => (
              <TabsTrigger key={s} value={s}>
                {t(`invoices.${s}`)}
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
        <div className="relative min-w-56 flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-4 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            type="search"
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder={t("invoices.search")}
            aria-label={t("invoices.search")}
            className="h-11 rounded-full bg-panel pl-10"
          />
        </div>
      </div>

      <section className="panel overflow-hidden">
        {list.isLoading ? (
          <div className="grid gap-3 p-5">
            {[0, 1, 2].map((i) => (
              <Skeleton key={i} className="h-14 rounded-2xl" />
            ))}
          </div>
        ) : items.length === 0 ? (
          <p className="px-6 py-14 text-center text-muted-foreground">
            {search
              ? t("invoices.noResults")
              : status === "paid"
                ? t("invoices.emptyPaid")
                : t("invoices.emptyOpen")}
          </p>
        ) : (
          <ul className="divide-y divide-border/60" data-arrow-nav="rows">
            {items.map((inv) => {
              const due = dueLabel(inv, t, i18n.language);
              return (
                <ItemMenu
                  key={inv.id}
                  actions={[
                    { label: t("itemMenu.open"), icon: Expand, onSelect: () => setOpen(inv) },
                    share.action({
                      kind: "invoice",
                      id: inv.id,
                      name: inv.payee,
                      spaceId: inv.space_id,
                    }),
                    share.space({
                      kind: "invoice",
                      id: inv.id,
                      name: inv.payee,
                      spaceId: inv.space_id,
                    }),
                  ]}
                >
                  <li className="flex items-center gap-2 pr-3 sm:pr-4">
                    <button
                      type="button"
                      onClick={() => setOpen(inv)}
                      className="flex min-w-0 flex-1 items-center gap-4 px-5 py-4 text-left transition-colors hover:bg-accent/50 sm:px-7"
                    >
                      <span className="min-w-0 flex-1">
                        <span className="flex items-center gap-1.5">
                          <span
                            className={cn(
                              "truncate font-medium",
                              inv.status === "cancelled" && "text-muted-foreground line-through",
                            )}
                          >
                            {inv.payee}
                          </span>
                          <SpaceMark still spaceId={inv.space_id} />
                        </span>
                        <span className={cn("mt-0.5 block text-sm", toneClass[due.tone])}>
                          {due.text}
                        </span>
                      </span>
                      <span className="numeral shrink-0 text-lg tabular-nums">
                        {formatMoney(inv.amount_minor, inv.currency, i18n.language)}
                      </span>
                    </button>
                    {inv.status === "open" && (
                      <Button
                        variant="ghost"
                        size="icon"
                        className="size-(--control-sm) shrink-0 rounded-full text-muted-foreground hover:text-foreground"
                        aria-label={`${t("invoices.markPaid")}: ${inv.payee}`}
                        onClick={() =>
                          pay.mutate(
                            { id: inv.id },
                            {
                              onSuccess: () => toast.success(t("invoices.paidToast")),
                              onError: (e) => toast.error(errorMessage(e, t)),
                            },
                          )
                        }
                      >
                        <Check />
                      </Button>
                    )}
                  </li>
                </ItemMenu>
              );
            })}
          </ul>
        )}
      </section>

      {share.dialog}
      <InvoiceSheet
        invoice={open === "new" ? null : open}
        isNew={open === "new"}
        currency={mainCurrency}
        onClose={() => setOpen(null)}
      />
    </div>
  );
}

function CopyButton({ value }: { value: string }) {
  const { t } = useTranslation();
  const [done, setDone] = useState(false);
  return (
    <Button
      type="button"
      variant="ghost"
      size="icon"
      className="size-11 shrink-0 rounded-full"
      aria-label={t("invoices.copy")}
      disabled={!value}
      onClick={async () => {
        await navigator.clipboard.writeText(value.replaceAll(" ", ""));
        setDone(true);
        setTimeout(() => setDone(false), 1500);
      }}
    >
      {done ? <Check /> : <Copy />}
    </Button>
  );
}

const toMajor = (minor: number, currency: string) =>
  (minor / 10 ** currencyDigits(currency)).toFixed(currencyDigits(currency));

function InvoiceSheet({
  invoice,
  isNew,
  currency,
  onClose,
}: {
  invoice: Invoice | null;
  isNew: boolean;
  currency: string;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const create = useCreateInvoice();
  const update = useUpdateInvoice();
  const pay = usePayInvoice();
  const reopen = useReopenInvoice();
  const del = useDeleteInvoice();
  const [confirm, setConfirm] = useState(false);
  const [current, setCurrent] = useState<Invoice | null>(invoice);
  useRecentItem(
    current && { kind: "bill", id: current.id, title: current.payee, spaceId: current.space_id },
  );
  const doc = useDocumentFile(current?.document_id ?? null);
  const empty = {
    payee: "",
    amount: "",
    currency,
    issue: "",
    due: "",
    reference: "",
    iban: "",
    notes: "",
  };
  const [f, setF] = useState(empty);
  const defaultSpace = useDefaultSpace();
  const [space, setSpace] = useState<Space>(defaultSpace);

  // biome-ignore lint/correctness/useExhaustiveDependencies: reset only when the target changes
  useEffect(() => {
    setCurrent(invoice);
    setF(
      invoice
        ? {
            payee: invoice.payee,
            amount: toMajor(invoice.amount_minor, invoice.currency),
            currency: invoice.currency,
            issue: invoice.issue_date ?? "",
            due: invoice.due_date ?? "",
            reference: invoice.reference,
            iban: invoice.iban,
            notes: invoice.notes,
          }
        : { ...empty },
    );
    setSpace(defaultSpace);
  }, [invoice, isNew]);

  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const open = isNew || !!invoice;

  const submit = () => {
    const minor = parseMoney(f.amount, f.currency);
    if (minor === null || !f.payee.trim()) {
      toast.error(t("validation.required"));
      return;
    }
    const body = {
      payee: f.payee,
      amount_minor: minor,
      currency: f.currency,
      issue_date: f.issue || null,
      due_date: f.due || null,
      reference: f.reference,
      iban: f.iban,
      notes: f.notes,
    };
    if (current) {
      update.mutate(
        { id: current.id, ...body },
        {
          onSuccess: (inv) => {
            setCurrent(inv);
            toast.success(t("settings.saved"));
          },
          onError,
        },
      );
    } else {
      create.mutate({ ...body, space }, { onSuccess: onClose, onError });
    }
  };

  const field = (key: keyof typeof f, label: string, props: React.ComponentProps<"input"> = {}) => (
    <div className="grid gap-2">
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
    <Sheet open={open} onOpenChange={(o) => !o && onClose()}>
      <SheetContent size="xl" className="gap-0 overflow-y-auto">
        <SheetHeader className="pb-4">
          <SheetTitle className="pr-10 text-xl font-medium">
            {current ? current.payee : t("invoices.new")}
          </SheetTitle>
          {current && (
            <SheetDescription className="numeral text-3xl text-foreground tabular-nums">
              {formatMoney(current.amount_minor, current.currency, i18n.language)}
            </SheetDescription>
          )}
        </SheetHeader>

        <div className="grid gap-6 px-6 pb-8">
          {current && (
            <div className="flex flex-wrap gap-2">
              {current.status === "open" ? (
                <Button
                  className="h-11 rounded-full px-5"
                  disabled={pay.isPending}
                  onClick={() =>
                    pay.mutate(
                      { id: current.id },
                      {
                        onSuccess: (inv) => {
                          setCurrent(inv);
                          toast.success(t("invoices.paidToast"));
                        },
                        onError,
                      },
                    )
                  }
                >
                  <Check />
                  {t("invoices.markPaid")}
                </Button>
              ) : (
                <Button
                  variant="outline"
                  className="h-11 rounded-full px-5"
                  onClick={() => reopen.mutate(current.id, { onSuccess: setCurrent, onError })}
                >
                  <RotateCcw />
                  {t("invoices.reopen")}
                </Button>
              )}
              <span
                className={cn(
                  "self-center text-sm",
                  toneClass[dueLabel(current, t, i18n.language).tone],
                )}
              >
                {dueLabel(current, t, i18n.language).text}
              </span>
            </div>
          )}

          <form
            className="grid gap-4 sm:grid-cols-2"
            onSubmit={(e) => {
              e.preventDefault();
              submit();
            }}
          >
            <div className="sm:col-span-2">
              {field("payee", t("invoices.payee"), { autoFocus: isNew })}
            </div>
            {field("amount", t("invoices.amount"), { inputMode: "decimal", placeholder: "0.00" })}
            {field("currency", t("invoices.currency"), {
              maxLength: 3,
              className: "h-11 rounded-xl uppercase",
            })}
            {field("issue", t("invoices.issueDate"), { type: "date" })}
            {field("due", t("invoices.dueDate"), { type: "date" })}
            <div className="grid gap-2 sm:col-span-2">
              <Label htmlFor={`${ids}-reference`}>{t("invoices.reference")}</Label>
              <div className="flex gap-1">
                <Input
                  id={`${ids}-reference`}
                  value={f.reference}
                  onChange={(e) => setF({ ...f, reference: e.target.value })}
                  className="h-11 rounded-xl font-mono text-sm"
                />
                <CopyButton value={f.reference} />
              </div>
            </div>
            <div className="grid gap-2 sm:col-span-2">
              <Label htmlFor={`${ids}-iban`}>{t("invoices.iban")}</Label>
              <div className="flex gap-1">
                <Input
                  id={`${ids}-iban`}
                  value={f.iban}
                  onChange={(e) => setF({ ...f, iban: e.target.value })}
                  className="h-11 rounded-xl font-mono text-sm"
                />
                <CopyButton value={f.iban} />
              </div>
            </div>
            <div className="grid gap-2 sm:col-span-2">
              <Label htmlFor={`${ids}-notes`}>{t("invoices.notes")}</Label>
              <Textarea
                id={`${ids}-notes`}
                value={f.notes}
                onChange={(e) => setF({ ...f, notes: e.target.value })}
                className="min-h-16 rounded-xl"
              />
            </div>
            {!current && (
              <SpacePicker value={space} onChange={setSpace} className="sm:col-span-2" />
            )}
            <div className="flex flex-wrap gap-2 sm:col-span-2">
              <Button
                type="submit"
                variant={current ? "outline" : "default"}
                className="h-11 rounded-full px-6"
                disabled={create.isPending || update.isPending}
              >
                {(create.isPending || update.isPending) && <Loader2 className="animate-spin" />}
                {current ? t("invoices.save") : t("invoices.create")}
              </Button>
              {current && (
                <Button
                  type="button"
                  variant="ghost"
                  className="ml-auto h-11 rounded-full px-4 text-destructive hover:text-destructive"
                  onClick={() => setConfirm(true)}
                >
                  <Trash2 />
                  {t("invoices.delete")}
                </Button>
              )}
            </div>
          </form>

          {current?.document_id && (
            <div className="grid gap-3">
              <div className="flex items-center justify-between">
                <p className="flex items-center gap-2 text-sm font-medium">
                  <FileText className="size-4" />
                  {t("nav.documents")}
                </p>
                <Link
                  to="/documents"
                  search={{ open: current.document_id }}
                  className="text-sm text-muted-foreground hover:text-foreground"
                >
                  {t("invoices.openDocument")}
                </Link>
              </div>
              {doc.data && canPreview(doc.data.type) ? (
                <FilePreview blob={doc.data} mime={doc.data.type} />
              ) : (
                <Skeleton className="h-60 rounded-2xl" />
              )}
            </div>
          )}
        </div>

        <Dialog open={confirm} onOpenChange={setConfirm}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>{t("invoices.delete")}</DialogTitle>
              <DialogDescription>
                {t("invoices.deleteConfirm", { payee: current?.payee })}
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
                  current &&
                  del.mutate(current.id, {
                    onSuccess: () => {
                      setConfirm(false);
                      onClose();
                    },
                    onError,
                  })
                }
              >
                {t("invoices.delete")}
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      </SheetContent>
    </Sheet>
  );
}
