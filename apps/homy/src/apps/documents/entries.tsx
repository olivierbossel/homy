import {
  categoryName,
  type DocumentEntry,
  type EntryLink,
  type EntryTarget,
  formatDate,
  formatMoney,
  localTimeZone,
  parseMoney,
  useAccounts,
  useCategories,
  useCreateDocumentEntry,
  useDismissDocumentEntry,
  useDocumentEntries,
  useUnlinkDocumentEntry,
} from "@homy/core";
import { Link as RouterLink } from "@tanstack/react-router";
import { CalendarDays, Link2Off, Loader2, Receipt, Repeat, Wallet } from "lucide-react";
import { type ReactNode, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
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
import { errorMessage } from "@/lib/errors";

const icons: Record<EntryTarget, typeof Receipt> = {
  bill: Receipt,
  expense: Wallet,
  subscription: Repeat,
  event: CalendarDays,
};

/** Where an entry is shown: its app's page, opened on it when the page knows how. */
function entryLink(l: EntryLink): { to: string; search?: Record<string, string> } {
  switch (l.target) {
    case "bill":
      return { to: "/money/bills", search: { open: l.id } };
    case "expense":
      return { to: "/money/accounts" };
    case "subscription":
      return { to: "/money/recurring" };
    case "event":
      return {
        to: "/calendar",
        search: l.date ? { open: l.id, date: l.date } : { open: l.id },
      };
  }
}

/** What a document gave in other apps, and the entries it could still give. */
export function DocumentEntries({ documentId }: { documentId: string }) {
  const { t, i18n } = useTranslation();
  const data = useDocumentEntries(documentId).data;
  const unlink = useUnlinkDocumentEntry();
  if (!data || (data.links.length === 0 && data.suggestions.length === 0)) return null;
  return (
    <section className="grid gap-3" aria-label={t("docs.entries.title")}>
      <h3 className="text-sm font-medium text-muted-foreground">{t("docs.entries.title")}</h3>
      {data.links.length > 0 && (
        <ul className="flex flex-wrap gap-2">
          {data.links.map((l) => {
            const Icon = icons[l.target];
            const go = entryLink(l);
            return (
              <li
                key={`${l.target}-${l.id}`}
                className="inline-flex items-center rounded-full bg-secondary text-sm"
              >
                <RouterLink
                  to={go.to}
                  search={go.search}
                  aria-label={t("docs.entries.open", { title: l.title })}
                  className="inline-flex h-(--control-sm) items-center gap-2 rounded-full pr-1 pl-3.5 hover:underline"
                >
                  <Icon className="size-4 text-muted-foreground" />
                  <span className="max-w-48 truncate">{l.title}</span>
                  {l.amount_minor != null && l.currency && (
                    <span className="tabular-nums text-muted-foreground">
                      {formatMoney(Math.abs(l.amount_minor), l.currency, i18n.language)}
                    </span>
                  )}
                  {l.date && (
                    <span className="tabular-nums text-muted-foreground">
                      {formatDate(l.date, i18n.language)}
                    </span>
                  )}
                </RouterLink>
                <Button
                  variant="destructive-ghost"
                  size="icon"
                  className="size-(--control-sm) rounded-full"
                  aria-label={t("docs.entries.unlink", { title: l.title })}
                  disabled={unlink.isPending}
                  onClick={() =>
                    unlink.mutate(
                      { documentId, target: l.target, entryId: l.id },
                      {
                        onSuccess: () => toast.success(t("docs.entries.unlinked")),
                        onError: (e) => toast.error(errorMessage(e, t)),
                      },
                    )
                  }
                >
                  <Link2Off className="size-4" />
                </Button>
              </li>
            );
          })}
        </ul>
      )}
      {data.suggestions.map((s) => (
        <Suggestion key={s.key || s.target} documentId={documentId} entry={s} />
      ))}
    </section>
  );
}

/** One suggested entry, its fields editable, to add or dismiss. */
function Suggestion({ documentId, entry }: { documentId: string; entry: DocumentEntry }) {
  const { t } = useTranslation();
  const create = useCreateDocumentEntry();
  const dismiss = useDismissDocumentEntry();
  const [e, setE] = useState<DocumentEntry>(entry);
  useEffect(() => setE(entry), [entry]);
  const Icon = icons[e.target];
  const attaching = e.target === "expense" && !!e.transaction_id;
  const label = attaching ? t("docs.entries.attach") : t(`docs.entries.create.${e.target}`);
  const valid = isReady(e);
  return (
    <form
      className="grid gap-4 rounded-2xl bg-secondary/60 p-4"
      aria-label={t(`docs.entries.targets.${e.target}`)}
      onSubmit={(ev) => {
        ev.preventDefault();
        const body: DocumentEntry =
          e.target === "event" ? { ...e, tz: localTimeZone(), time: e.time || null } : e;
        create.mutate(
          { documentId, entry: body },
          {
            onSuccess: () =>
              toast.success(
                attaching ? t("docs.entries.attached") : t(`docs.entries.created.${e.target}`),
              ),
            onError: (err) => toast.error(errorMessage(err, t)),
          },
        );
      }}
    >
      <div className="flex items-center gap-2">
        <Icon className="size-4 text-muted-foreground" />
        <span className="text-sm font-medium">{t(`docs.entries.targets.${e.target}`)}</span>
        <span className="text-xs text-muted-foreground">· {t("docs.entries.suggested")}</span>
      </div>
      <Fields e={e} setE={setE} />
      <div className="flex flex-wrap gap-2">
        <Button type="submit" className="rounded-full" disabled={!valid || create.isPending}>
          {create.isPending && <Loader2 className="animate-spin" />}
          {label}
        </Button>
        <Button
          type="button"
          variant="ghost"
          className="rounded-full"
          disabled={dismiss.isPending}
          onClick={() =>
            dismiss.mutate(
              { documentId, target: e.target, key: e.key || undefined },
              { onError: (err) => toast.error(errorMessage(err, t)) },
            )
          }
        >
          {t("docs.entries.dismiss")}
        </Button>
      </div>
    </form>
  );
}

/** Nothing is missing to add it as it is. */
export function isReady(e: DocumentEntry): boolean {
  switch (e.target) {
    case "bill":
      return !!e.payee.trim() && e.amount_minor > 0;
    case "expense":
      return !!e.transaction_id || (!!e.account_id && e.amount_minor > 0 && !!e.booked_on);
    case "subscription":
      return !!e.name.trim() && e.amount_minor > 0;
    case "event":
      return !!e.title.trim() && !!e.date;
  }
}

function Fields({ e, setE }: { e: DocumentEntry; setE: (e: DocumentEntry) => void }) {
  const { t, i18n } = useTranslation();
  switch (e.target) {
    case "bill":
      return (
        <div className="grid gap-3 sm:grid-cols-2">
          <Text
            label={t("docs.entries.payee")}
            value={e.payee}
            onChange={(payee) => setE({ ...e, payee })}
          />
          <Amount
            value={e.amount_minor}
            currency={e.currency}
            onChange={(amount_minor) => setE({ ...e, amount_minor })}
          />
          <Day
            label={t("docs.entries.dueDate")}
            value={e.due_date ?? ""}
            onChange={(d) => setE({ ...e, due_date: d || null })}
          />
          {e.exact && (
            <p className="self-end text-sm text-muted-foreground sm:pb-2.5">
              {t("docs.entries.exact")}
            </p>
          )}
        </div>
      );
    case "expense":
      return e.transaction_id && e.matched ? (
        <div className="grid gap-2 text-sm">
          <p>
            {t("docs.entries.matches", {
              payee: e.matched.payee,
              amount: formatMoney(
                Math.abs(e.matched.amount_minor),
                e.matched.currency,
                i18n.language,
              ),
              date: formatDate(e.matched.booked_on, i18n.language),
              account: e.matched.account,
            })}
          </p>
          <button
            type="button"
            className="justify-self-start text-primary underline-offset-4 hover:underline"
            onClick={() => setE({ ...e, transaction_id: null })}
          >
            {t("docs.entries.newInstead")}
          </button>
        </div>
      ) : (
        <ExpenseFields e={e} setE={setE} />
      );
    case "subscription":
      return (
        <div className="grid gap-3 sm:grid-cols-2">
          <Text
            label={t("docs.entries.name")}
            value={e.name}
            onChange={(name) => setE({ ...e, name })}
          />
          <Amount
            value={e.amount_minor}
            currency={e.currency}
            onChange={(amount_minor) => setE({ ...e, amount_minor })}
          />
          <Pick
            label={t("docs.entries.interval")}
            value={e.interval}
            onChange={(interval) => setE({ ...e, interval })}
            options={(["week", "month", "quarter", "year"] as const).map((i) => [
              i,
              t(`docs.entries.intervals.${i}`),
            ])}
          />
          <Day
            label={t("docs.entries.startDate")}
            value={e.anchor_date ?? ""}
            onChange={(d) => setE({ ...e, anchor_date: d || null })}
          />
        </div>
      );
    case "event":
      return (
        <div className="grid gap-3 sm:grid-cols-2">
          <Text
            label={t("docs.entries.eventTitle")}
            value={e.title}
            onChange={(title) => setE({ ...e, title })}
            wide
          />
          <Day
            label={t("docs.entries.date")}
            value={e.date}
            onChange={(date) => date && setE({ ...e, date })}
          />
          <Field label={t("docs.entries.time")} hint={t("docs.entries.timeHint")}>
            {(id) => (
              <Input
                id={id}
                type="time"
                value={e.time ?? ""}
                onChange={(ev) => setE({ ...e, time: ev.target.value || null })}
                className="h-(--control-sm) rounded-xl bg-background"
              />
            )}
          </Field>
          <Text
            label={t("docs.entries.location")}
            value={e.location ?? ""}
            onChange={(location) => setE({ ...e, location })}
            wide
          />
        </div>
      );
  }
}

function ExpenseFields({
  e,
  setE,
}: {
  e: Extract<DocumentEntry, { target: "expense" }>;
  setE: (e: DocumentEntry) => void;
}) {
  const { t, i18n } = useTranslation();
  const accounts = (useAccounts().data ?? []).filter((a) => !a.archived);
  const categories = (useCategories().data ?? []).filter((c) => c.kind === "expense");
  const NONE = "none";
  return (
    <div className="grid gap-3 sm:grid-cols-2">
      <Text
        label={t("docs.entries.payee")}
        value={e.payee ?? ""}
        onChange={(payee) => setE({ ...e, payee })}
      />
      <Amount
        value={e.amount_minor}
        currency={e.currency}
        onChange={(amount_minor) => setE({ ...e, amount_minor })}
      />
      <Pick
        label={t("docs.entries.account")}
        value={e.account_id ?? ""}
        onChange={(account_id) => {
          const a = accounts.find((x) => x.id === account_id);
          setE({ ...e, account_id, currency: a?.currency ?? e.currency });
        }}
        options={accounts.map((a) => [a.id, a.name])}
      />
      <Day
        label={t("docs.entries.date")}
        value={e.booked_on}
        onChange={(booked_on) => booked_on && setE({ ...e, booked_on })}
      />
      <Pick
        label={t("docs.entries.category")}
        value={e.category_id ?? NONE}
        onChange={(c) => setE({ ...e, category_id: c === NONE ? null : c })}
        options={[
          [NONE, t("docs.entries.noCategory")],
          ...categories
            .map((c) => [c.id, categoryName(c, t)] as [string, string])
            .sort((a, b) => a[1].localeCompare(b[1], i18n.language)),
        ]}
      />
    </div>
  );
}

function Field({
  label,
  hint,
  wide,
  children,
}: {
  label: string;
  hint?: string;
  wide?: boolean;
  children: (id: string) => ReactNode;
}) {
  const id = useId();
  return (
    <div className={wide ? "grid gap-1.5 sm:col-span-2" : "grid gap-1.5"}>
      <Label htmlFor={id}>{label}</Label>
      {children(id)}
      {hint && <p className="text-xs text-muted-foreground">{hint}</p>}
    </div>
  );
}

function Text({
  label,
  value,
  onChange,
  wide,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  wide?: boolean;
}) {
  return (
    <Field label={label} wide={wide}>
      {(id) => (
        <Input
          id={id}
          value={value}
          onChange={(ev) => onChange(ev.target.value)}
          className="h-(--control-sm) rounded-xl bg-background"
        />
      )}
    </Field>
  );
}

function Day({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
}) {
  return (
    <Field label={label}>
      {(id) => (
        <Input
          id={id}
          type="date"
          value={value}
          onChange={(ev) => onChange(ev.target.value)}
          className="h-(--control-sm) rounded-xl bg-background"
        />
      )}
    </Field>
  );
}

/** An amount in major units, as typed (no currency sign). */
function majorText(minor: number, currency: string, locale: string): string {
  return formatMoney(minor, currency, locale)
    .replace(/[^\d.,'’\s-]/g, "")
    .trim();
}

/** An amount typed in major units, kept in minor units. */
function Amount({
  value,
  currency,
  onChange,
}: {
  value: number;
  currency: string;
  onChange: (minor: number) => void;
}) {
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const [text, setText] = useState(majorText(value, currency, locale));
  useEffect(() => setText(majorText(value, currency, locale)), [value, currency, locale]);
  return (
    <Field label={`${t("docs.entries.amount")} (${currency})`}>
      {(id) => (
        <Input
          id={id}
          inputMode="decimal"
          value={text}
          onChange={(ev) => setText(ev.target.value)}
          onBlur={() => {
            const n = parseMoney(text, currency);
            if (n === null || n <= 0) setText(majorText(value, currency, locale));
            else onChange(n);
          }}
          className="h-(--control-sm) rounded-xl bg-background tabular-nums"
        />
      )}
    </Field>
  );
}

function Pick({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: [string, string][];
  onChange: (v: string) => void;
}) {
  return (
    <Field label={label}>
      {(id) => (
        <Select value={value} onValueChange={onChange}>
          <SelectTrigger id={id} className="h-(--control-sm) w-full rounded-xl bg-background">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {options.map(([v, l]) => (
              <SelectItem key={v} value={v}>
                {l}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      )}
    </Field>
  );
}
