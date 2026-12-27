import {
  currencyDigits,
  type DocumentKind,
  documentKinds,
  extractionMoney,
  formatDate,
  formatMoney,
  type InboxItem,
  inboxTitle,
  PHOTO_TYPES,
  type Space,
  useAppEnabled,
  useDefaultSpace,
  useDeleteInboxItem,
  useDismissInboxItem,
  useFileInboxItem,
  useInbox,
  useInboxFile,
  useRetryInboxItem,
} from "@homy/core";
import {
  Archive,
  Bot,
  Camera,
  CheckCircle2,
  Expand,
  FileText,
  Images,
  Inbox as InboxIcon,
  Loader2,
  Receipt,
  RotateCcw,
  Trash2,
  TriangleAlert,
  Upload,
} from "lucide-react";
import { type ComponentProps, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { FilePreview } from "@/components/file-preview";
import { type ItemActions, ItemMenu } from "@/components/item-menu";
import { AddingTo, SpaceMark, SpacePicker, useSpaceCard } from "@/components/spaces";
import { Button } from "@/components/ui/button";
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
import { useSendFiles } from "@/lib/send-files";
import { cn } from "@/lib/utils";

function useIsDesktop() {
  const query = "(min-width: 1024px)";
  const [desktop, setDesktop] = useState(() => window.matchMedia(query).matches);
  useEffect(() => {
    const m = window.matchMedia(query);
    const on = () => setDesktop(m.matches);
    m.addEventListener("change", on);
    return () => m.removeEventListener("change", on);
  }, []);
  return desktop;
}

export function InboxPage() {
  const { t } = useTranslation();
  const inbox = useInbox("open");
  const desktop = useIsDesktop();
  const [selected, setSelected] = useState<string | null>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  const cameraRef = useRef<HTMLInputElement>(null);

  const items = inbox.data?.items ?? [];
  const current = items.find((i) => i.id === selected) ?? null;
  // On desktop keep something selected so the review pane is never empty.
  useEffect(() => {
    if (desktop && !current && items.length) setSelected(items[0]?.id ?? null);
  }, [desktop, current, items]);

  const { sendFiles, pending } = useSendFiles();
  const dismiss = useDismissInboxItem();
  const retry = useRetryInboxItem();
  const del = useDeleteInboxItem();
  const onError = (e: unknown) => toast.error(errorMessage(e, t));
  const closeIf = (id: string) => () => setSelected((s) => (s === id ? null : s));
  const card = useSpaceCard();
  // What an item's context menu (right click, long press) offers.
  const itemActions = (item: InboxItem): ItemActions => [
    { label: t("itemMenu.open"), icon: Expand, onSelect: () => setSelected(item.id) },
    item.status === "failed" || item.error
      ? {
          label: t("inbox.retry"),
          icon: RotateCcw,
          onSelect: () => retry.mutate(item.id, { onError }),
        }
      : {
          label: t("inbox.dismiss"),
          icon: Archive,
          onSelect: () => dismiss.mutate(item.id, { onSuccess: closeIf(item.id), onError }),
        },
    card.action(item.space_id),
    {
      label: t("inbox.delete"),
      icon: Trash2,
      destructive: true,
      separated: true,
      onSelect: () => del.mutate(item.id, { onSuccess: closeIf(item.id), onError }),
    },
  ];

  const waiting = (inbox.data?.counts.review ?? 0) + (inbox.data?.counts.processing ?? 0);

  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <header className="flex flex-wrap items-end justify-between gap-4 px-2 pt-4 pb-2 lg:pt-10">
        <div>
          <h1 className="text-4xl font-light tracking-tight">{t("nav.inbox")}</h1>
          {inbox.data && (
            <p className="mt-1 text-sm text-muted-foreground tabular-nums">
              {t("inbox.waiting", { count: waiting })}
            </p>
          )}
          {/* What is sent here waits in the member's own space until it is filed. */}
          <AddingTo space="mine" className="mt-1.5" />
        </div>
        <div className="flex flex-wrap gap-2">
          <input
            ref={cameraRef}
            type="file"
            accept="image/*"
            capture="environment"
            className="sr-only"
            tabIndex={-1}
            onChange={(e) => {
              void sendFiles(e.target.files);
              e.target.value = "";
            }}
          />
          <input
            ref={fileRef}
            type="file"
            multiple
            accept="image/*,application/pdf,text/plain"
            className="sr-only"
            tabIndex={-1}
            onChange={(e) => {
              void sendFiles(e.target.files);
              e.target.value = "";
            }}
          />
          <Button
            variant="outline"
            className="lg:hidden"
            onClick={() => cameraRef.current?.click()}
          >
            <Camera />
            {t("inbox.scan")}
          </Button>
          <Button onClick={() => fileRef.current?.click()}>
            {pending ? <Loader2 className="animate-spin" /> : <Upload />}
            {t("inbox.upload")}
          </Button>
        </div>
      </header>

      {inbox.isLoading ? (
        <div className="panel grid gap-3 p-(--panel-pad)">
          {[0, 1, 2].map((i) => (
            <Skeleton key={i} className="h-16 rounded-2xl" />
          ))}
        </div>
      ) : items.length === 0 ? (
        <section className="panel flex flex-col items-center gap-4 px-6 py-16 text-center">
          <span className="tile size-14" style={tileStyle("inbox")}>
            <InboxIcon className="size-6" strokeWidth={1.5} />
          </span>
          <div>
            <p className="text-lg font-medium">{t("inbox.emptyTitle")}</p>
            <p className="mx-auto mt-1 max-w-md text-muted-foreground">{t("inbox.emptyBody")}</p>
          </div>
        </section>
      ) : (
        <div className="grid gap-(--gutter) lg:grid-cols-[minmax(18rem,24rem)_1fr]">
          <ul
            className="panel focus-inset h-fit divide-y divide-border/60 overflow-hidden"
            data-arrow-nav="rows"
          >
            {items.map((item) => (
              <ItemMenu key={item.id} actions={itemActions(item)}>
                <QueueRow
                  item={item}
                  active={desktop && item.id === current?.id}
                  onClick={() => setSelected(item.id)}
                />
              </ItemMenu>
            ))}
          </ul>
          {desktop && (
            <section className="panel p-(--panel-pad)">
              {current ? (
                <Review item={current} onDone={() => setSelected(null)} />
              ) : (
                <p className="text-muted-foreground">{t("inbox.pickOne")}</p>
              )}
            </section>
          )}
        </div>
      )}

      {card.dialog}
      {!desktop && (
        <Sheet open={!!current} onOpenChange={(o) => !o && setSelected(null)}>
          <SheetContent
            side="bottom"
            className="max-h-[92dvh] overflow-y-auto rounded-t-[1.75rem] px-5 pb-8"
          >
            {current && (
              <>
                <SheetHeader className="px-0">
                  <SheetTitle className="text-lg">{inboxTitle(current)}</SheetTitle>
                  <SheetDescription>{current.filename}</SheetDescription>
                </SheetHeader>
                <Review item={current} onDone={() => setSelected(null)} hideTitle />
              </>
            )}
          </SheetContent>
        </Sheet>
      )}
    </div>
  );
}

function StatusLine({ item }: { item: InboxItem }) {
  const { t } = useTranslation();
  if (item.status === "processing")
    return (
      <span className="inline-flex items-center gap-1.5">
        <Loader2 className="size-3.5 animate-spin" />
        {t("inbox.processing")}
      </span>
    );
  if (item.status === "failed")
    return (
      <span className="inline-flex items-center gap-1.5 text-destructive">
        <TriangleAlert className="size-3.5" />
        {t("inbox.failed")}
      </span>
    );
  return <span>{t(`inbox.${item.status}`)}</span>;
}

function QueueRow({
  item,
  active,
  onClick,
  ...li
}: {
  item: InboxItem;
  active: boolean;
  onClick: () => void;
} & ComponentProps<"li">) {
  const { t, i18n } = useTranslation();
  const money = extractionMoney(item.extraction);
  return (
    <li {...li}>
      <button
        type="button"
        onClick={onClick}
        aria-current={active || undefined}
        className={cn(
          "flex w-full items-center gap-3 px-4 py-3.5 text-left transition-colors hover:bg-accent/50",
          active && "bg-accent/70 hover:bg-accent/70",
        )}
      >
        <span className="grid size-10 shrink-0 place-items-center rounded-2xl bg-secondary text-muted-foreground">
          {item.source === "agent" ? (
            <Bot className="size-4.5" strokeWidth={1.5} />
          ) : (
            <FileText className="size-4.5" strokeWidth={1.5} />
          )}
        </span>
        <span className="min-w-0 flex-1">
          <span className="block truncate font-medium">{inboxTitle(item)}</span>
          <span className="mt-0.5 flex items-center gap-2 text-sm text-muted-foreground">
            <StatusLine item={item} />
            <span aria-hidden>·</span>
            <span className="tabular-nums">{formatDate(item.created_at, i18n.language)}</span>
            <SpaceMark still spaceId={item.space_id} />
          </span>
        </span>
        {money.amount > 0 && (
          <span className="numeral shrink-0 text-base tabular-nums">
            {formatMoney(Math.round(money.amount * 100), money.currency || "CHF", i18n.language)}
          </span>
        )}
        {!money.amount && item.source === "agent" && (
          <span className="sr-only">{t("inbox.fromAgent")}</span>
        )}
      </button>
    </li>
  );
}

function Review({
  item,
  onDone,
  hideTitle = false,
}: {
  item: InboxItem;
  onDone: () => void;
  hideTitle?: boolean;
}) {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const file = useInboxFile(item.id);
  const fileItem = useFileInboxItem();
  const dismiss = useDismissInboxItem();
  const retry = useRetryInboxItem();
  const del = useDeleteInboxItem();
  const x = item.extraction;
  const m = extractionMoney(x);
  const defaultSpace = useDefaultSpace();
  const [space, setSpace] = useState<Space>(defaultSpace);

  const [form, setForm] = useState({
    title: "",
    kind: "other" as DocumentKind,
    date: "",
    tags: "",
  });
  useEffect(() => {
    setForm({
      title: x?.title || "",
      kind: (documentKinds as readonly string[]).includes(x?.kind ?? "")
        ? (x?.kind as DocumentKind)
        : "other",
      date: x?.date || "",
      tags: (x?.tags ?? []).join(", "),
    });
  }, [x]);

  const onError = (err: unknown) => toast.error(errorMessage(err, t));
  const busy = fileItem.isPending || dismiss.isPending || retry.isPending || del.isPending;
  const canBill = m.amount > 0 && !!m.payee;

  const photosOn = useAppEnabled("photos");
  const canPhoto = photosOn && (PHOTO_TYPES as readonly string[]).includes(item.mime);
  const asPhoto = canPhoto && x?.kind === "photo";
  const submit = (target: "document" | "invoice" | "photo") =>
    fileItem.mutate(
      {
        id: item.id,
        target,
        title: form.title || null,
        kind: target === "invoice" ? "invoice" : form.kind,
        doc_date: form.date || null,
        tags: form.tags.split(","),
        ...(target !== "invoice" && { space }),
        ...(target === "invoice" && {
          payee: m.payee,
          amount_minor: Math.round(m.amount * 10 ** currencyDigits(m.currency || "CHF")),
          currency: m.currency || null,
          due_date: m.due_date || null,
          reference: m.reference || null,
          iban: m.iban || null,
        }),
      },
      {
        onSuccess: () => {
          toast.success(t(target === "photo" ? "inbox.filedPhotoToast" : "inbox.filedToast"));
          onDone();
        },
        onError,
      },
    );
  const sourceLabel =
    item.source === "agent"
      ? t("inbox.fromAgent")
      : item.source === "email"
        ? t("inbox.fromEmail")
        : t("inbox.fromApp");

  return (
    <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_minmax(18rem,22rem)]">
      <FilePreview blob={file.data} mime={item.mime} className="xl:h-[34rem] xl:max-h-[34rem]" />
      <div className="grid content-start gap-5">
        {!hideTitle && (
          <div>
            <p className="text-sm text-muted-foreground">
              {sourceLabel}
              {item.note && ` · “${item.note}”`}
            </p>
            <h2 className="mt-1 text-xl font-medium">{inboxTitle(item)}</h2>
          </div>
        )}

        {item.status === "processing" && (
          <p className="flex items-center gap-2 text-muted-foreground">
            <Loader2 className="size-4 animate-spin" />
            {t("inbox.processing")}
          </p>
        )}
        {item.error && (
          <p className="rounded-2xl bg-destructive/10 p-3 text-sm text-destructive">{item.error}</p>
        )}
        {item.status === "review" && !x && !item.error && (
          <p className="text-sm text-muted-foreground">{t("inbox.noAi")}</p>
        )}

        {x && (
          <div className="grid gap-3 rounded-2xl bg-secondary/70 p-4">
            {x.summary && <p className="text-sm">{x.summary}</p>}
            {m.amount > 0 && (
              <dl className="grid grid-cols-2 gap-x-4 gap-y-2 text-sm">
                <dt className="text-muted-foreground">{t("inbox.amount")}</dt>
                <dd className="numeral text-right text-lg tabular-nums">
                  {formatMoney(Math.round(m.amount * 100), m.currency, i18n.language)}
                </dd>
                {m.payee && (
                  <>
                    <dt className="text-muted-foreground">{t("inbox.payee")}</dt>
                    <dd className="text-right">{m.payee}</dd>
                  </>
                )}
                {m.due_date && (
                  <>
                    <dt className="text-muted-foreground">{t("inbox.due")}</dt>
                    <dd className="text-right tabular-nums">
                      {formatDate(m.due_date, i18n.language)}
                    </dd>
                  </>
                )}
                {m.reference && (
                  <>
                    <dt className="text-muted-foreground">{t("inbox.reference")}</dt>
                    <dd className="truncate text-right font-mono text-xs">{m.reference}</dd>
                  </>
                )}
              </dl>
            )}
            <p className="text-xs text-muted-foreground tabular-nums">
              {x.guessed
                ? t("inbox.guessed")
                : t("inbox.confidence", { value: Math.round((item.confidence ?? 0) * 100) })}
            </p>
          </div>
        )}

        {item.status !== "processing" && (
          <form
            className="grid gap-4"
            onSubmit={(e) => {
              e.preventDefault();
              submit("document");
            }}
          >
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-title`}>{t("docs.title")}</Label>
              <Input
                id={`${ids}-title`}
                value={form.title}
                placeholder={item.filename}
                onChange={(e) => setForm({ ...form, title: e.target.value })}
                className="h-11 rounded-xl"
              />
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div className="grid gap-2">
                <Label htmlFor={`${ids}-kind`}>{t("docs.kind")}</Label>
                <Select
                  value={form.kind}
                  onValueChange={(v) => setForm({ ...form, kind: v as DocumentKind })}
                >
                  <SelectTrigger id={`${ids}-kind`} className="w-full">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {documentKinds.map((k) => (
                      <SelectItem key={k} value={k}>
                        {t(`kinds.${k}`)}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
              <div className="grid gap-2">
                <Label htmlFor={`${ids}-date`}>{t("docs.date")}</Label>
                <Input
                  id={`${ids}-date`}
                  type="date"
                  value={form.date}
                  onChange={(e) => setForm({ ...form, date: e.target.value })}
                  className="h-11 rounded-xl"
                />
              </div>
            </div>
            <div className="grid gap-2">
              <Label htmlFor={`${ids}-tags`}>{t("docs.tags")}</Label>
              <Input
                id={`${ids}-tags`}
                value={form.tags}
                placeholder={t("docs.tagsHint")}
                onChange={(e) => setForm({ ...form, tags: e.target.value })}
                className="h-11 rounded-xl"
              />
            </div>
            <SpacePicker value={space} onChange={setSpace} />
            {canBill && (
              <p className="text-xs text-muted-foreground">
                {x?.qr_bill ? `${t("invoices.fromQr")} · ` : ""}
                {t("inbox.moneyHint")}
              </p>
            )}
            <div className="flex flex-wrap gap-2">
              {canBill && (
                <Button
                  type="button"
                  className="h-11 rounded-full px-5"
                  disabled={busy}
                  onClick={() => submit("invoice")}
                >
                  {fileItem.isPending ? <Loader2 className="animate-spin" /> : <Receipt />}
                  {t("invoices.fileAsInvoice")}
                </Button>
              )}
              {canPhoto && (
                <Button
                  type="button"
                  variant={asPhoto ? "default" : "outline"}
                  className="h-11 rounded-full px-5"
                  disabled={busy}
                  onClick={() => submit("photo")}
                >
                  <Images />
                  {t("photos.saveToPhotos")}
                </Button>
              )}
              <Button
                type="submit"
                variant={canBill || asPhoto ? "outline" : "default"}
                className="h-11 rounded-full px-5"
                disabled={busy}
              >
                {!canBill && fileItem.isPending ? (
                  <Loader2 className="animate-spin" />
                ) : (
                  <CheckCircle2 />
                )}
                {t("inbox.file")}
              </Button>
              {item.status === "failed" || item.error ? (
                <Button
                  type="button"
                  variant="outline"
                  className="h-11 rounded-full px-5"
                  disabled={busy}
                  onClick={() => retry.mutate(item.id, { onError })}
                >
                  <RotateCcw />
                  {t("inbox.retry")}
                </Button>
              ) : (
                <Button
                  type="button"
                  variant="outline"
                  className="h-11 rounded-full px-5"
                  disabled={busy}
                  onClick={() => dismiss.mutate(item.id, { onSuccess: onDone, onError })}
                >
                  {t("inbox.dismiss")}
                </Button>
              )}
              <Button
                type="button"
                variant="ghost"
                size="icon"
                className="ml-auto size-11 rounded-full text-muted-foreground hover:text-destructive"
                aria-label={t("inbox.delete")}
                disabled={busy}
                onClick={() => del.mutate(item.id, { onSuccess: onDone, onError })}
              >
                <Trash2 />
              </Button>
            </div>
          </form>
        )}
      </div>
    </div>
  );
}
