import {
  currencyDigits,
  daysUntil,
  formatDate,
  formatMoney,
  formatRelativeDays,
  parseMoney,
  type Space,
  type Subscription,
  type SubscriptionInterval,
  type SubscriptionStatus,
  type SubscriptionSuggestion,
  subscriptionIntervals,
  useCategories,
  useCreateSubscription,
  useCurrentHousehold,
  useDefaultSpace,
  useDeleteSubscription,
  useRecentItem,
  useSubscription,
  useSubscriptionSuggestions,
  useSubscriptionSummary,
  useSubscriptions,
  useUpdateSubscription,
} from "@homy/core";
import type { TFunction } from "i18next";
import { Expand, Loader2, Pause, Play, Plus, Repeat, Sparkles, Trash2, X } from "lucide-react";
import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ItemMenu } from "@/components/item-menu";
import { SourceDocumentLink } from "@/components/source-document-link";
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
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { errorMessage } from "@/lib/errors";
import { tileStyle } from "@/lib/modules";
import { useOpenParam } from "@/lib/open-param";
import { cn } from "@/lib/utils";
import { CategorySelect } from "../accounts/page";
import { MoneyHeader } from "../header";

export function intervalLabel(t: TFunction, interval: string, count: number) {
  return count > 1 ? t(`subs.everyN.${interval}`, { count }) : t(`subs.everyOne.${interval}`);
}

/** Sort currencies so the household's comes first. */
function byMain(totals: Record<string, number>, main: string) {
  return Object.entries(totals).sort(([a], [b]) =>
    a === main ? -1 : b === main ? 1 : a.localeCompare(b),
  );
}

type Draft = Partial<Subscription> | null;

export function SubscriptionsPage() {
  const share = useShareAction();
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<SubscriptionStatus>("current");
  const [open, setOpen] = useState<Draft>(null);
  const linked = useOpenParam("/money/recurring", undefined, { new: () => setOpen({}) });
  const linkedOne = useSubscription(linked?.id ?? null).data;
  useEffect(() => {
    if (linkedOne) setOpen(linkedOne);
  }, [linkedOne]);
  const list = useSubscriptions(status);
  const summary = useSubscriptionSummary().data;
  const suggestions = useSubscriptionSuggestions().data ?? [];
  const main = useCurrentHousehold()?.currency ?? "CHF";
  const monthly = byMain(summary?.monthly_total ?? {}, main);
  const yearly = byMain(summary?.yearly_total ?? {}, main);
  const items = list.data ?? [];

  return (
    <div className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <MoneyHeader
        main={{
          label: t("subs.new"),
          shortLabel: t("money.addShort"),
          icon: Plus,
          onSelect: () => setOpen({}),
        }}
      />

      <section className="panel flex flex-wrap items-end justify-between gap-6 p-(--panel-pad)">
        <div className="flex items-center gap-4">
          <span className="tile size-12 [&_svg]:size-5" style={tileStyle("subscriptions")}>
            <Repeat strokeWidth={1.75} />
          </span>
          <div>
            <p className="text-sm text-muted-foreground">{t("subs.perMonth")}</p>
            {summary ? (
              <p className="numeral text-4xl tabular-nums sm:text-5xl">
                {formatMoney(monthly[0]?.[1] ?? 0, monthly[0]?.[0] ?? main, i18n.language)}
              </p>
            ) : (
              <Skeleton className="mt-1 h-12 w-48 rounded-xl" />
            )}
            {monthly.slice(1).map(([c, v]) => (
              <p key={c} className="numeral text-lg tabular-nums text-muted-foreground">
                + {formatMoney(v, c, i18n.language)}
              </p>
            ))}
          </div>
        </div>
        {summary && summary.active_count > 0 && (
          <div className="flex flex-wrap gap-2 text-sm">
            <span className="rounded-full bg-secondary px-3 py-1.5 tabular-nums">
              {t("subs.perYear", {
                amount: yearly.map(([c, v]) => formatMoney(v, c, i18n.language)).join(" + "),
              })}
            </span>
            <span className="rounded-full bg-secondary px-3 py-1.5">
              {t("subs.activeCount", { count: summary.active_count })}
            </span>
            {summary.deadlines.length > 0 && (
              <span className="rounded-full bg-warning/15 px-3 py-1.5 text-warning-foreground">
                {t("subs.deadlineSoon", { count: summary.deadlines.length })}
              </span>
            )}
          </div>
        )}
      </section>

      <Tabs value={status} onValueChange={(v) => setStatus(v as SubscriptionStatus)}>
        <TabsList className="w-fit max-w-full justify-start overflow-x-auto rounded-full bg-secondary p-1 ring-1 ring-border [scrollbar-width:none]">
          <TabsTrigger value="current">{t("subs.current")}</TabsTrigger>
          <TabsTrigger value="cancelled">{t("subs.cancelledTab")}</TabsTrigger>
          <TabsTrigger value="all">{t("subs.all")}</TabsTrigger>
        </TabsList>
      </Tabs>

      <section className="panel overflow-hidden">
        {list.isLoading ? (
          <div className="grid gap-3 p-5">
            {[0, 1, 2].map((i) => (
              <Skeleton key={i} className="h-14 rounded-2xl" />
            ))}
          </div>
        ) : items.length === 0 ? (
          <p className="mx-auto max-w-md px-6 py-14 text-center text-muted-foreground">
            {status === "cancelled" ? t("subs.emptyCancelled") : t("subs.empty")}
          </p>
        ) : (
          <ul className="divide-y divide-border/60" data-arrow-nav="rows">
            {items.map((s) => (
              <ItemMenu
                key={s.id}
                actions={[
                  { label: t("itemMenu.open"), icon: Expand, onSelect: () => setOpen(s) },
                  share.action({
                    kind: "subscription",
                    id: s.id,
                    name: s.name,
                    spaceId: s.space_id,
                  }),
                  share.space({
                    kind: "subscription",
                    id: s.id,
                    name: s.name,
                    spaceId: s.space_id,
                  }),
                ]}
              >
                <li>
                  <SubscriptionRow sub={s} onOpen={() => setOpen(s)} />
                </li>
              </ItemMenu>
            ))}
          </ul>
        )}
      </section>

      {suggestions.length > 0 && status !== "cancelled" && (
        <Suggestions items={suggestions} onAdd={(s) => setOpen(s)} />
      )}

      {share.dialog}
      <SubscriptionSheet draft={open} currency={main} onClose={() => setOpen(null)} />
    </div>
  );
}

function SubscriptionRow({ sub, onOpen }: { sub: Subscription; onOpen: () => void }) {
  const { t, i18n } = useTranslation();
  const lang = i18n.language;
  const deadlineSoon = sub.cancel_by && daysUntil(sub.cancel_by) <= 30;
  const status =
    sub.status === "paused"
      ? t("subs.paused")
      : sub.status === "cancelled"
        ? t("subs.cancelled")
        : sub.next_renewal
          ? t("subs.renews", { when: formatRelativeDays(daysUntil(sub.next_renewal), lang) })
          : intervalLabel(t, sub.interval, sub.interval_count);
  return (
    <button
      type="button"
      onClick={onOpen}
      className="flex w-full items-center gap-4 px-5 py-4 text-left transition-colors hover:bg-accent/50 sm:px-7"
    >
      <span className="min-w-0 flex-1">
        <span
          className={cn(
            "block truncate font-medium",
            sub.status !== "active" && "text-muted-foreground",
          )}
        >
          {sub.name}
          <SpaceMark still spaceId={sub.space_id} className="ml-1.5 align-middle" />
        </span>
        <span className="mt-0.5 flex flex-wrap gap-x-2 text-sm text-muted-foreground">
          <span>{status}</span>
          {sub.status === "active" && (
            <span className="max-sm:hidden">
              · {intervalLabel(t, sub.interval, sub.interval_count)}
            </span>
          )}
          {deadlineSoon && sub.cancel_by && (
            <span className="text-warning-foreground sm:before:mr-2 sm:before:content-['·']">
              {t("subs.cancelBy", { date: formatDate(sub.cancel_by, lang) })}
            </span>
          )}
        </span>
      </span>
      <span className="shrink-0 text-right">
        <span
          className={cn(
            "numeral block text-lg tabular-nums",
            sub.status !== "active" && "text-muted-foreground",
          )}
        >
          {formatMoney(sub.monthly_minor, sub.currency, lang)}
          <span className="ml-1 text-xs text-muted-foreground">{t("subs.perMonthShort")}</span>
        </span>
        {!(sub.interval === "month" && sub.interval_count === 1) && (
          <span className="block text-xs text-muted-foreground tabular-nums">
            {t("subs.billed", { amount: formatMoney(sub.amount_minor, sub.currency, lang) })}
          </span>
        )}
      </span>
    </button>
  );
}

function Suggestions({
  items,
  onAdd,
}: {
  items: SubscriptionSuggestion[];
  onAdd: (s: Partial<Subscription>) => void;
}) {
  const { t, i18n } = useTranslation();
  return (
    <section className="panel p-(--panel-pad)">
      <header className="mb-3 flex items-center gap-2">
        <Sparkles className="size-4 text-primary" />
        <h2 className="font-medium">{t("subs.suggestions")}</h2>
      </header>
      <p className="mb-3 text-sm text-muted-foreground">{t("subs.suggestionsHint")}</p>
      <ul className="-mx-2 grid grid-cols-[minmax(0,1fr)]">
        {items.map((s) => (
          <li
            key={`${s.name}-${s.currency}`}
            className="flex items-center gap-3 rounded-2xl px-2 py-2"
          >
            <span className="min-w-0 flex-1">
              <span className="block truncate font-medium">{s.name}</span>
              <span className="block text-sm text-muted-foreground">
                {t("subs.suggestionLine", {
                  interval: intervalLabel(t, s.interval, 1),
                  count: s.occurrences,
                })}
              </span>
            </span>
            <span className="numeral shrink-0 tabular-nums">
              {formatMoney(s.amount_minor, s.currency, i18n.language)}
            </span>
            <Button
              variant="outline"
              className="h-(--control-sm) shrink-0 rounded-full px-4"
              onClick={() =>
                onAdd({
                  name: s.name,
                  amount_minor: s.amount_minor,
                  currency: s.currency,
                  interval: s.interval,
                  interval_count: 1,
                  anchor_date: s.anchor_date,
                })
              }
            >
              <Plus />
              {t("subs.add")}
            </Button>
          </li>
        ))}
      </ul>
    </section>
  );
}

const toMajor = (minor: number, currency: string) =>
  (minor / 10 ** currencyDigits(currency)).toFixed(currencyDigits(currency));

function SubscriptionSheet({
  draft,
  currency,
  onClose,
}: {
  draft: Draft;
  currency: string;
  onClose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const create = useCreateSubscription();
  const update = useUpdateSubscription();
  const del = useDeleteSubscription();
  const [confirm, setConfirm] = useState(false);
  const categories = useCategories().data ?? [];
  const existing = draft?.id ? (draft as Subscription) : null;
  useRecentItem(
    existing && {
      kind: "subscription",
      id: existing.id,
      title: existing.name,
      spaceId: existing.space_id,
    },
  );
  const [f, setF] = useState({
    name: "",
    amount: "",
    currency,
    interval: "month" as SubscriptionInterval,
    count: "1",
    anchor: "",
    notice: "",
    endsOn: "",
    categoryId: null as string | null,
    url: "",
    notes: "",
  });
  const defaultSpace = useDefaultSpace();
  const [space, setSpace] = useState<Space>(defaultSpace);

  useEffect(() => {
    if (!draft) return;
    setSpace(defaultSpace);
    const c = draft.currency ?? currency;
    setF({
      name: draft.name ?? "",
      amount: draft.amount_minor != null ? toMajor(draft.amount_minor, c) : "",
      currency: c,
      interval: (draft.interval as SubscriptionInterval) ?? "month",
      count: String(draft.interval_count ?? 1),
      anchor: draft.anchor_date ?? "",
      notice: draft.notice_days != null ? String(draft.notice_days) : "",
      endsOn: draft.ends_on ?? "",
      categoryId: draft.category_id ?? null,
      url: draft.url ?? "",
      notes: draft.notes ?? "",
    });
  }, [draft, currency, defaultSpace]);

  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const setStatus = (status: string) =>
    existing && update.mutate({ id: existing.id, status }, { onSuccess: onClose, onError });

  const submit = () => {
    const minor = parseMoney(f.amount, f.currency);
    if (minor === null || !f.name.trim()) {
      toast.error(t("validation.required"));
      return;
    }
    const notice = f.notice.trim() ? Number(f.notice) : null;
    const body = {
      name: f.name,
      amount_minor: minor,
      currency: f.currency,
      interval: f.interval,
      interval_count: Math.max(1, Number(f.count) || 1),
      anchor_date: f.anchor || undefined,
      notice_days: notice,
      ends_on: f.endsOn || null,
      category_id: f.categoryId,
      url: f.url,
      notes: f.notes,
    };
    if (existing) update.mutate({ id: existing.id, ...body }, { onSuccess: onClose, onError });
    else create.mutate({ ...body, space }, { onSuccess: onClose, onError });
  };

  const input = (
    key: Exclude<keyof typeof f, "categoryId">,
    label: string,
    props: React.ComponentProps<"input"> = {},
    hint?: string,
  ) => (
    <div className="grid content-start gap-2">
      <Label htmlFor={`${ids}-${key}`}>{label}</Label>
      <Input
        id={`${ids}-${key}`}
        value={f[key]}
        onChange={(e) => setF({ ...f, [key]: e.target.value })}
        className="h-11 rounded-xl"
        {...props}
      />
      {hint && <p className="text-xs text-muted-foreground">{hint}</p>}
    </div>
  );

  return (
    <Sheet open={!!draft} onOpenChange={(o) => !o && onClose()}>
      <SheetContent size="xl" className="gap-0 overflow-y-auto">
        <SheetHeader className="pb-4">
          <SheetTitle className="pr-10 text-xl font-medium">
            {existing ? existing.name : t("subs.new")}
          </SheetTitle>
          {existing && (
            <SheetDescription className="text-foreground">
              <span className="numeral text-3xl tabular-nums">
                {formatMoney(existing.monthly_minor, existing.currency, i18n.language)}
              </span>
              <span className="ml-1.5 text-muted-foreground">{t("subs.perMonthShort")}</span>
              {existing.next_renewal && (
                <span className="mt-1 block text-sm text-muted-foreground">
                  {t("subs.renews", {
                    when: formatDate(existing.next_renewal, i18n.language),
                  })}
                  {existing.cancel_by &&
                    ` · ${t("subs.cancelBy", { date: formatDate(existing.cancel_by, i18n.language) })}`}
                </span>
              )}
            </SheetDescription>
          )}
        </SheetHeader>

        <div className="grid gap-6 px-6 pb-8">
          {existing && (
            <div className="flex flex-wrap gap-2">
              {existing.status === "active" ? (
                <Button
                  variant="outline"
                  className="h-11 rounded-full px-5"
                  onClick={() => setStatus("paused")}
                >
                  <Pause />
                  {t("subs.pause")}
                </Button>
              ) : (
                <Button
                  variant="outline"
                  className="h-11 rounded-full px-5"
                  onClick={() => setStatus("active")}
                >
                  <Play />
                  {t("subs.resume")}
                </Button>
              )}
              {existing.status !== "cancelled" && (
                <Button
                  variant="outline"
                  className="h-11 rounded-full px-5"
                  onClick={() => setStatus("cancelled")}
                >
                  <X />
                  {t("subs.cancel")}
                </Button>
              )}
            </div>
          )}

          <form
            className="grid grid-cols-2 gap-4"
            onSubmit={(e) => {
              e.preventDefault();
              submit();
            }}
          >
            <div className="col-span-2">
              {input("name", t("subs.name"), { autoFocus: !existing })}
            </div>
            {input("amount", t("subs.amount"), { inputMode: "decimal", placeholder: "0.00" })}
            {input("currency", t("subs.currency"), {
              maxLength: 3,
              className: "h-11 rounded-xl uppercase",
            })}
            {input("count", t("subs.every"), { type: "number", min: 1, max: 52 })}
            <div className="grid content-start gap-2">
              <Label htmlFor={`${ids}-interval`}>{t("subs.interval")}</Label>
              <Select
                value={f.interval}
                onValueChange={(v) => setF({ ...f, interval: v as SubscriptionInterval })}
              >
                <SelectTrigger id={`${ids}-interval`} className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {subscriptionIntervals.map((i) => (
                    <SelectItem key={i} value={i}>
                      {t(`subs.intervals.${i}`)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="col-span-2">
              {input("anchor", t("subs.anchor"), { type: "date" }, t("subs.anchorHint"))}
            </div>
            {input(
              "notice",
              t("subs.notice"),
              { type: "number", min: 0, max: 730, inputMode: "numeric" },
              t("subs.noticeHint"),
            )}
            {input("endsOn", t("subs.endsOn"), { type: "date" })}
            <div className="grid content-start gap-2">
              <Label htmlFor={`${ids}-category`}>{t("subs.category")}</Label>
              <CategorySelect
                id={`${ids}-category`}
                value={f.categoryId}
                categories={categories.filter((c) => c.kind === "expense")}
                onChange={(categoryId) => setF({ ...f, categoryId })}
              />
            </div>
            {input("url", t("subs.url"), { type: "url", placeholder: "https://" })}
            <div className="grid gap-2 col-span-2">
              <Label htmlFor={`${ids}-notes`}>{t("subs.notes")}</Label>
              <Textarea
                id={`${ids}-notes`}
                value={f.notes}
                onChange={(e) => setF({ ...f, notes: e.target.value })}
                className="min-h-16 rounded-xl"
              />
            </div>
            {!existing && <SpacePicker value={space} onChange={setSpace} className="col-span-2" />}
            {existing && (
              <div className="col-span-2 grid">
                <SourceDocumentLink target="subscription" id={existing.id} />
              </div>
            )}
            <div className="flex flex-wrap gap-2 col-span-2">
              <Button
                type="submit"
                className="h-11 rounded-full px-6"
                disabled={create.isPending || update.isPending}
              >
                {(create.isPending || update.isPending) && <Loader2 className="animate-spin" />}
                {existing ? t("subs.save") : t("subs.create")}
              </Button>
              {existing && (
                <Button
                  type="button"
                  variant="ghost"
                  className="ml-auto h-11 rounded-full px-4 text-destructive hover:text-destructive"
                  onClick={() => setConfirm(true)}
                >
                  <Trash2 />
                  {t("subs.delete")}
                </Button>
              )}
            </div>
          </form>
        </div>

        <Dialog open={confirm} onOpenChange={setConfirm}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>{t("subs.delete")}</DialogTitle>
              <DialogDescription>
                {t("subs.deleteConfirm", { name: existing?.name })}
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
                  existing &&
                  del.mutate(existing.id, {
                    onSuccess: () => {
                      setConfirm(false);
                      onClose();
                    },
                    onError,
                  })
                }
              >
                {t("subs.delete")}
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      </SheetContent>
    </Sheet>
  );
}
