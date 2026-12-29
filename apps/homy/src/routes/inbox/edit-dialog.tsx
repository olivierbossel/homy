import {
  currencyDigits,
  type DocumentKind,
  documentKinds,
  folderPath,
  type InboxEdits,
  type InboxItem,
  type InboxPlace,
  inboxDetails,
  inboxPlace,
  parseMoney,
  type Space,
  useAcceptInboxItem,
  useAppEnabled,
  useDefaultSpace,
  useEditInboxItem,
  useFolders,
  useInboxFile,
} from "@homy/core";
import { Loader2, X } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { FilePreview } from "@/components/file-preview";
import { SpacePicker } from "@/components/spaces";
import { TagsInput } from "@/components/tags-input";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogContent,
  DialogDescription,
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
import { isImage } from "./kinds";

/** What Homy read of a document, to correct before accepting it. */
export function EditDialog({
  item,
  onClose,
  onReject,
  onAccepted,
}: {
  item: InboxItem | null;
  onClose: () => void;
  onReject: () => void;
  onAccepted: () => void;
}) {
  return (
    <Dialog open={!!item} onOpenChange={(o) => !o && onClose()}>
      <DialogContent size="3xl">
        {item && (
          <Form
            key={item.id}
            item={item}
            onClose={onClose}
            onReject={onReject}
            onAccepted={onAccepted}
          />
        )}
      </DialogContent>
    </Dialog>
  );
}

function Form({
  item,
  onClose,
  onReject,
  onAccepted,
}: {
  item: InboxItem;
  onClose: () => void;
  onReject: () => void;
  onAccepted: () => void;
}) {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const file = useInboxFile(item.id);
  const folders = useFolders().data ?? [];
  const accept = useAcceptInboxItem();
  const save = useEditInboxItem();
  const defaultSpace = useDefaultSpace();
  const on = {
    money: useAppEnabled("money"),
    photos: useAppEnabled("photos"),
    documents: useAppEnabled("documents"),
  };
  const image = isImage(item);
  const [start] = useState(() => inboxDetails(item));
  const [form, setForm] = useState(() => ({
    title: start.title,
    kind: start.kind,
    date: start.date,
    tags: start.tags,
    folder: item.edits?.folder_id ?? "",
    space: (item.edits?.space as Space | undefined) ?? defaultSpace,
    /** Empty until the member chooses: it follows the type. */
    place: (item.edits?.target ?? "") as InboxPlace | "",
    payee: start.payee,
    amount:
      start.amountMinor === null
        ? ""
        : (start.amountMinor / 10 ** currencyDigits(start.currency)).toFixed(
            currencyDigits(start.currency),
          ),
    currency: start.currency,
    due: start.dueDate,
    reference: start.reference,
    iban: start.iban,
  }));
  const set = (part: Partial<typeof form>) => setForm((f) => ({ ...f, ...part }));

  const amount = form.amount.trim() ? parseMoney(form.amount, form.currency) : null;
  const natural = inboxPlace(
    { kind: form.kind, payee: form.payee, amountMinor: amount },
    image,
    on,
  );
  const place = form.place || natural;
  const places: InboxPlace[] = [
    ...(on.documents ? (["document"] as const) : []),
    ...(on.money ? (["invoice"] as const) : []),
    ...(on.photos && image ? (["photo"] as const) : []),
  ];
  // The fields of a bill also show while its type says it is one, to complete it.
  const bill = on.money && (place === "invoice" || form.kind === "invoice");
  const payable = !!amount && !!form.payee.trim();
  const edits: InboxEdits = {
    target: form.place || null,
    title: form.title.trim() || null,
    kind: form.kind === "photo" ? null : form.kind,
    doc_date: form.date || null,
    tags: form.tags,
    folder_id: form.folder || null,
    space: form.space,
    ...(bill && {
      payee: form.payee.trim(),
      amount_minor: amount,
      currency: form.currency.trim().toUpperCase() || null,
      due_date: form.due || null,
      reference: form.reference.trim(),
      iban: form.iban.trim(),
    }),
  };
  const busy = accept.isPending || save.isPending;
  const wrong = bill && !!form.amount.trim() && amount === null;
  const onError = (e: unknown) => toast.error(errorMessage(e, t));

  return (
    <>
      <DialogHeader>
        <DialogTitle>{t("inbox.editTitle")}</DialogTitle>
        <DialogDescription className="pr-8 break-words">{item.filename}</DialogDescription>
      </DialogHeader>
      <DialogBody>
        <div className="grid grid-cols-[minmax(0,1fr)] gap-6 sm:grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)]">
          <FilePreview
            blob={file.data}
            mime={item.mime}
            name={item.filename}
            className="h-52 max-h-52 sm:h-96 sm:max-h-96"
          />
          <form
            id={`${ids}-form`}
            className="grid grid-cols-2 content-start gap-4"
            onSubmit={(e) => {
              e.preventDefault();
              if (busy || !place || wrong) return;
              accept.mutate(
                { id: item.id, ...edits, target: place },
                {
                  onSuccess: (filed) => {
                    onAccepted();
                    toast.success(t(`inbox.accepted.${filed.filed_as ?? "document"}`));
                  },
                  onError,
                },
              );
            }}
          >
            <div className="col-span-2 grid gap-2">
              <Label htmlFor={`${ids}-title`}>{t("docs.title")}</Label>
              <Input
                id={`${ids}-title`}
                value={form.title}
                placeholder={item.filename}
                onChange={(e) => set({ title: e.target.value })}
              />
            </div>
            <div className="grid content-start gap-2">
              <Label htmlFor={`${ids}-kind`}>{t("docs.kind")}</Label>
              <Select
                value={form.kind}
                onValueChange={(v) => set({ kind: v as DocumentKind | "photo" })}
              >
                <SelectTrigger id={`${ids}-kind`} className="w-full min-w-0">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {[...documentKinds, ...(start.kind === "photo" ? (["photo"] as const) : [])].map(
                    (k) => (
                      <SelectItem key={k} value={k}>
                        {t(`kinds.${k}`)}
                      </SelectItem>
                    ),
                  )}
                </SelectContent>
              </Select>
            </div>
            <div className="grid content-start gap-2">
              <Label htmlFor={`${ids}-date`}>{t("docs.date")}</Label>
              <Input
                id={`${ids}-date`}
                type="date"
                value={form.date}
                onChange={(e) => set({ date: e.target.value })}
              />
            </div>
            {bill && (
              <>
                <div className="col-span-2 grid gap-2">
                  <Label htmlFor={`${ids}-payee`}>{t("inbox.payee")}</Label>
                  <Input
                    id={`${ids}-payee`}
                    value={form.payee}
                    onChange={(e) => set({ payee: e.target.value })}
                  />
                </div>
                <div className="grid content-start gap-2">
                  <Label htmlFor={`${ids}-amount`}>
                    {t("inbox.amount")} ({form.currency})
                  </Label>
                  <Input
                    id={`${ids}-amount`}
                    inputMode="decimal"
                    value={form.amount}
                    aria-invalid={wrong || undefined}
                    onChange={(e) => set({ amount: e.target.value })}
                  />
                </div>
                <div className="grid content-start gap-2">
                  <Label htmlFor={`${ids}-due`}>{t("inbox.due")}</Label>
                  <Input
                    id={`${ids}-due`}
                    type="date"
                    value={form.due}
                    onChange={(e) => set({ due: e.target.value })}
                  />
                </div>
                <div className="col-span-2 grid gap-2">
                  <Label htmlFor={`${ids}-reference`}>{t("inbox.reference")}</Label>
                  <Input
                    id={`${ids}-reference`}
                    value={form.reference}
                    onChange={(e) => set({ reference: e.target.value })}
                  />
                </div>
                <div className="col-span-2 grid gap-2">
                  <Label htmlFor={`${ids}-iban`}>{t("inbox.iban")}</Label>
                  <Input
                    id={`${ids}-iban`}
                    value={form.iban}
                    onChange={(e) => set({ iban: e.target.value })}
                  />
                </div>
                {!payable && (
                  <p className="col-span-2 text-xs text-muted-foreground">{t("inbox.billNeeds")}</p>
                )}
              </>
            )}
            <div className="col-span-2 grid gap-2">
              <Label htmlFor={`${ids}-tags`}>{t("docs.tags")}</Label>
              <TagsInput id={`${ids}-tags`} value={form.tags} onChange={(tags) => set({ tags })} />
            </div>
            {place ? (
              <div className="grid content-start gap-2">
                <Label htmlFor={`${ids}-place`}>{t("inbox.place")}</Label>
                <Select value={place} onValueChange={(v) => set({ place: v as InboxPlace })}>
                  <SelectTrigger id={`${ids}-place`} className="w-full min-w-0">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {places.map((p) => (
                      <SelectItem key={p} value={p} disabled={p === "invoice" && !payable}>
                        {t(`inbox.places.${p}`)}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
            ) : (
              <p className="col-span-2 text-sm text-muted-foreground">{t("inbox.noPlace")}</p>
            )}
            {place && place !== "photo" && on.documents && (
              <div className="grid content-start gap-2">
                <Label htmlFor={`${ids}-folder`}>{t("docs.folder")}</Label>
                <Select
                  value={form.folder || "none"}
                  onValueChange={(v) => set({ folder: v === "none" ? "" : v })}
                >
                  <SelectTrigger id={`${ids}-folder`} className="w-full min-w-0">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="none">{t("docs.noFolder")}</SelectItem>
                    {folders
                      .map((f) => ({ id: f.id, path: folderPath(folders, f.id) }))
                      .sort((a, b) =>
                        a.path.localeCompare(b.path, i18n.language, { numeric: true }),
                      )
                      .map((f) => (
                        <SelectItem key={f.id} value={f.id}>
                          {f.path}
                        </SelectItem>
                      ))}
                  </SelectContent>
                </Select>
              </div>
            )}
            <SpacePicker
              className="col-span-2"
              value={form.space}
              onChange={(space) => set({ space })}
            />
          </form>
        </div>
      </DialogBody>
      <DialogActions>
        <Button
          type="button"
          variant="ghost"
          className="mr-auto text-destructive hover:text-destructive"
          disabled={busy}
          onClick={onReject}
        >
          <X />
          <span className="max-sm:sr-only">{t("inbox.reject")}</span>
        </Button>
        <Button
          type="button"
          variant="outline"
          disabled={busy || wrong}
          onClick={() =>
            save.mutate(
              { id: item.id, ...edits },
              {
                onSuccess: () => {
                  onClose();
                  toast.success(t("inbox.saved"));
                },
                onError,
              },
            )
          }
        >
          {t("inbox.save")}
        </Button>
        <Button
          type="submit"
          form={`${ids}-form`}
          disabled={busy || !place || wrong || (place === "invoice" && !payable)}
        >
          {accept.isPending && <Loader2 className="animate-spin" />}
          {t("inbox.accept")}
        </Button>
      </DialogActions>
    </>
  );
}
