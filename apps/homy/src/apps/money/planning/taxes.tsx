import {
  formatDate,
  formatMoney,
  type TaxGroup,
  useCurrentHousehold,
  useExportTaxReport,
  useSetTaxSettings,
  useTaxCountries,
  useTaxReport,
  useTaxSettings,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { ChevronDown, FileText, Landmark, TriangleAlert, Upload } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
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

/** The always-visible "indicative only" notice. */
export function TaxNotice({ text }: { text?: string }) {
  const { t } = useTranslation();
  return (
    <p
      role="note"
      className="flex items-start gap-3 rounded-2xl bg-warning/15 px-4 py-3 text-sm font-medium ring-1 ring-warning/40"
    >
      <TriangleAlert className="mt-0.5 size-4 shrink-0 text-warning-foreground" aria-hidden />
      {text ?? t("planning.tax.notice")}
    </p>
  );
}

/** The tax year: payments by group, year-end balances and documents. Indicative only. */
export function TaxesPage() {
  const { t, i18n } = useTranslation();
  const ids = useId();
  const lang = i18n.language.startsWith("fr") ? "fr" : "en";
  const thisYear = new Date().getFullYear();
  const [year, setYear] = useState(thisYear - 1);
  const household = useCurrentHousehold();
  const admin = household?.role === "owner" || household?.role === "admin";
  const countries = useTaxCountries().data ?? [];
  const settings = useTaxSettings().data;
  const setSettings = useSetTaxSettings();
  const report = useTaxReport(year, lang);
  const exp = useExportTaxReport();
  const country = countries.find((c) => c.code === settings?.country);
  const names = new Intl.DisplayNames([i18n.language], { type: "region" });
  const save = (country: string | null, region: string | null) =>
    setSettings.mutate({ country, region }, { onError: (e) => toast.error(errorMessage(e, t)) });
  const download = (format: "csv" | "pdf") =>
    exp.mutate(
      { year, lang, format },
      {
        onSuccess: (blob) => {
          const url = URL.createObjectURL(blob);
          const a = document.createElement("a");
          a.href = url;
          a.download = `homy-tax-${year}.${format}`;
          a.click();
          URL.revokeObjectURL(url);
        },
        onError: (e) => toast.error(errorMessage(e, t)),
      },
    );
  const r = report.data;
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      <MoneyHeader>
        {settings?.country && (
          <div className="flex gap-2">
            <Button
              variant="secondary"
              className="rounded-full"
              disabled={exp.isPending}
              onClick={() => download("csv")}
            >
              <Upload /> {t("planning.tax.exportCsv")}
            </Button>
            <Button
              variant="secondary"
              className="rounded-full"
              disabled={exp.isPending}
              onClick={() => download("pdf")}
            >
              <Upload /> {t("planning.tax.exportPdf")}
            </Button>
          </div>
        )}
      </MoneyHeader>
      <TaxNotice text={r?.notice} />
      <section className="panel grid gap-4 p-(--panel-pad)" aria-labelledby="money-tax">
        <h2 id="money-tax" className="font-medium">
          {t("planning.tax.title")}
        </h2>
        <div className="grid gap-3 sm:grid-cols-3">
          <div className="grid gap-2">
            <label htmlFor={`${ids}-year`} className="text-sm font-medium">
              {t("planning.tax.year")}
            </label>
            <Select value={String(year)} onValueChange={(v) => setYear(Number(v))}>
              <SelectTrigger id={`${ids}-year`} className="h-11 w-full rounded-xl">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {[0, 1, 2, 3, 4].map((i) => (
                  <SelectItem key={i} value={String(thisYear - i)}>
                    {thisYear - i}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <div className="grid gap-2">
            <label htmlFor={`${ids}-country`} className="text-sm font-medium">
              {t("planning.tax.country")}
            </label>
            <Select
              value={settings?.country ?? NONE}
              disabled={!admin}
              onValueChange={(v) => save(v === NONE ? null : v, null)}
            >
              <SelectTrigger id={`${ids}-country`} className="h-11 w-full rounded-xl">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value={NONE}>—</SelectItem>
                {countries.map((c) => (
                  <SelectItem key={c.code} value={c.code}>
                    {names.of(c.code)}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          {country && country.regions.length > 0 && (
            <div className="grid gap-2">
              <label htmlFor={`${ids}-region`} className="text-sm font-medium">
                {t("planning.tax.region")}
              </label>
              <Select
                value={settings?.region ?? NONE}
                disabled={!admin}
                onValueChange={(v) => save(country.code, v === NONE ? null : v)}
              >
                <SelectTrigger id={`${ids}-region`} className="h-11 w-full rounded-xl">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value={NONE}>{t("planning.tax.noRegion")}</SelectItem>
                  {country.regions.map((r) => (
                    <SelectItem key={r} value={r}>
                      {r}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          )}
        </div>
        {!admin && <p className="text-xs text-muted-foreground">{t("planning.tax.onlyAdmins")}</p>}
        {!settings?.country && (
          <p className="text-sm text-muted-foreground">{t("planning.tax.choose")}</p>
        )}
      </section>
      {report.isLoading ? (
        <Skeleton className="h-40 rounded-2xl" />
      ) : (
        r &&
        r.groups.length > 0 && (
          <>
            <section className="panel p-(--panel-pad)" aria-label={t("planning.tax.title")}>
              <ul className="grid divide-y divide-border/60">
                {r.groups.map((g) => (
                  <GroupRow key={g.key} group={g} />
                ))}
              </ul>
            </section>
            <div className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter) xl:grid-cols-2">
              <section className="panel p-(--panel-pad)" aria-labelledby="money-tax-year-end">
                <header className="mb-3 flex items-center gap-3">
                  <span
                    className="tile size-10 [&_svg]:size-4 [&_svg]:stroke-[1.75]"
                    style={tileStyle("accounts")}
                  >
                    <Landmark />
                  </span>
                  <h2 id="money-tax-year-end" className="font-medium">
                    {t("planning.tax.yearEnd")}
                  </h2>
                </header>
                <ul className="grid gap-1.5 text-sm">
                  {r.year_end.map((b) => (
                    <li key={b.account_id} className="flex items-baseline gap-3">
                      <span className="min-w-0 flex-1 truncate">
                        {b.name}
                        {b.as_of && (
                          <span className="text-xs text-muted-foreground">
                            {" · "}
                            {formatDate(b.as_of, i18n.language)}
                          </span>
                        )}
                      </span>
                      <span className="numeral tabular-nums">
                        {b.balance_minor == null
                          ? t("planning.tax.noBalance")
                          : formatMoney(b.balance_minor, b.currency, i18n.language)}
                      </span>
                    </li>
                  ))}
                </ul>
              </section>
              {r.documents.length > 0 && (
                <section className="panel p-(--panel-pad)" aria-labelledby="money-tax-documents">
                  <header className="mb-3 flex items-center gap-3">
                    <span
                      className="tile size-10 [&_svg]:size-4 [&_svg]:stroke-[1.75]"
                      style={tileStyle("documents")}
                    >
                      <FileText />
                    </span>
                    <h2 id="money-tax-documents" className="font-medium">
                      {t("planning.tax.documents")}
                    </h2>
                  </header>
                  <ul className="grid gap-1.5 text-sm">
                    {r.documents.map((d) => (
                      <li key={d.id}>
                        <Link
                          to="/documents"
                          search={{ open: d.id }}
                          className="underline-offset-4 hover:underline"
                        >
                          {d.title}
                        </Link>
                      </li>
                    ))}
                  </ul>
                </section>
              )}
            </div>
          </>
        )
      )}
    </div>
  );
}

function GroupRow({ group: g }: { group: TaxGroup }) {
  const { t, i18n } = useTranslation();
  const [open, setOpen] = useState(false);
  const panel = useId();
  const total = g.totals
    .map((x) => formatMoney(x.total_minor, x.currency, i18n.language))
    .join(" + ");
  return (
    <li className="py-3" aria-label={t(`planning.tax.group.${g.key}`)}>
      <button
        type="button"
        aria-expanded={open}
        aria-controls={panel}
        disabled={g.lines.length === 0}
        onClick={() => setOpen((o) => !o)}
        className="flex w-full items-center gap-3 text-left"
      >
        <span className="min-w-0 flex-1">
          <span className="block font-medium">{t(`planning.tax.group.${g.key}`)}</span>
          <span className="block truncate text-xs text-muted-foreground">
            {g.reference}
            {g.lines.length > 0 && ` · ${t("planning.tax.payments", { count: g.lines.length })}`}
          </span>
        </span>
        <span className={cn("numeral tabular-nums", !total && "text-muted-foreground")}>
          {total || "—"}
        </span>
        {g.lines.length > 0 && (
          <ChevronDown
            className={cn(
              "size-4 text-muted-foreground transition-transform",
              open && "rotate-180",
            )}
            aria-hidden
          />
        )}
      </button>
      {open && (
        <ul id={panel} className="mt-2 grid gap-1 text-sm">
          {g.lines.map((l) => (
            <li key={l.id} className="flex items-baseline gap-3">
              <span className="w-24 shrink-0 text-xs text-muted-foreground">
                {formatDate(l.booked_on, i18n.language)}
              </span>
              <span className="min-w-0 flex-1 truncate">
                {l.payee || l.description}
                <span className="text-muted-foreground"> · {l.account_name}</span>
              </span>
              <span className="numeral tabular-nums">
                {formatMoney(l.amount_minor, l.currency, i18n.language)}
              </span>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}
