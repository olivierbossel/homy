import {
  type DataExport,
  type DataImport,
  type ExportScope,
  formatBytes,
  formatDate,
  type ImportSummary,
  type ImportTarget,
  skippedCount,
  useDeleteExport,
  useExportLink,
  useExports,
  useImportArchive,
  useImports,
  useMe,
  useRequestExport,
} from "@homy/core";
import { useQueryClient } from "@tanstack/react-query";
import { Download, FileDown, Loader2, Trash2, Upload } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemAction, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { errorMessage } from "@/lib/errors";
import { Section } from "./settings-ui";

/** Settings → You → Your data: take it to another Homy, or bring it in from one. */
export function DataSettings() {
  return (
    <div className="grid gap-8">
      <ExportData />
      <ImportData />
    </div>
  );
}

function ExportData() {
  const { t } = useTranslation();
  const [scope, setScope] = useState<ExportScope>("mine");
  const request = useRequestExport();
  const exports = useExports().data ?? [];
  return (
    <Section title={t("portability.exportTitle")} hint={t("portability.exportHint")}>
      <div className="grid gap-4">
        <div className="grid gap-2 sm:max-w-sm">
          <Label htmlFor="export-scope">{t("portability.scope")}</Label>
          <Select value={scope} onValueChange={(v) => setScope(v as ExportScope)}>
            <SelectTrigger id="export-scope">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="mine">{t("portability.scopeMine")}</SelectItem>
              <SelectItem value="everything">{t("portability.scopeEverything")}</SelectItem>
            </SelectContent>
          </Select>
          <p className="text-sm text-muted-foreground">
            {t(scope === "mine" ? "portability.scopeMineHint" : "portability.scopeEverythingHint")}
          </p>
        </div>
        <div>
          <Button
            disabled={request.isPending}
            onClick={() =>
              request.mutate(scope, {
                onSuccess: () => toast.success(t("portability.exportStarted")),
                onError: (e) => toast.error(errorMessage(e, t)),
              })
            }
          >
            <Upload />
            {t("portability.export")}
          </Button>
        </div>
        {exports.length > 0 && (
          <ul className="divide-y divide-border" aria-label={t("portability.exports")}>
            {exports.map((e) => (
              <ExportRow key={e.id} exp={e} />
            ))}
          </ul>
        )}
      </div>
    </Section>
  );
}

function ExportRow({ exp }: { exp: DataExport }) {
  const { t, i18n } = useTranslation();
  const link = useExportLink();
  const del = useDeleteExport();
  const ready = exp.status === "ready";
  const when = formatDate(exp.created_at, i18n.language);
  const label = t("portability.exportOf", {
    date: when,
    scope: t(`portability.scopeShort.${exp.scope}`, { defaultValue: exp.scope }),
  });
  const download = () => {
    window.location.href = link(exp);
  };
  const actions: ItemAction[] = [
    ...(ready ? [{ label: t("portability.download"), icon: Download, onSelect: download }] : []),
    {
      label: t("portability.delete"),
      icon: Trash2,
      destructive: true,
      separated: ready,
      onSelect: () =>
        del.mutate(exp.id, {
          onSuccess: () => toast.success(t("portability.deleted")),
          onError: (e) => toast.error(errorMessage(e, t)),
        }),
    },
  ];
  return (
    <ItemMenu actions={actions}>
      <li className="flex items-center gap-3 py-3">
        <div className="min-w-0 flex-1">
          <p className="truncate">{label}</p>
          <p className="text-sm text-muted-foreground">
            {exp.status === "failed"
              ? t("portability.exportFailed", { error: exp.error ?? "" })
              : ready
                ? t("portability.readyUntil", {
                    size: formatBytes(exp.size_bytes ?? 0, i18n.language),
                    date: formatDate(exp.expires_at, i18n.language),
                  })
                : t("portability.preparing")}
          </p>
        </div>
        {ready ? (
          <Button asChild variant="outline" size="sm">
            <a href={link(exp)} download>
              <Download />
              {t("portability.download")}
            </a>
          </Button>
        ) : exp.status !== "failed" ? (
          <Loader2 className="size-4 animate-spin text-muted-foreground" aria-hidden />
        ) : (
          <Badge variant="destructive">{t("portability.failed")}</Badge>
        )}
        <ItemMenuButton actions={actions} label={label} />
      </li>
    </ItemMenu>
  );
}

function ImportData() {
  const { t, i18n } = useTranslation();
  const role = useMe().data?.role;
  const manager = role === "owner" || role === "admin";
  const [target, setTarget] = useState<ImportTarget>("mine");
  const [file, setFile] = useState<File | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const importing = useImportArchive();
  const imports = useImports().data ?? [];
  const p = importing.progress;
  useEverythingAfterImports(imports);
  return (
    <Section title={t("portability.importTitle")} hint={t("portability.importHint")}>
      <div className="grid gap-4">
        {manager && (
          <div className="grid gap-2 sm:max-w-sm">
            <Label htmlFor="import-target">{t("portability.target")}</Label>
            <Select value={target} onValueChange={(v) => setTarget(v as ImportTarget)}>
              <SelectTrigger id="import-target">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="mine">{t("portability.targetMine")}</SelectItem>
                <SelectItem value="family">{t("portability.targetFamily")}</SelectItem>
              </SelectContent>
            </Select>
            <p className="text-sm text-muted-foreground">
              {t(target === "mine" ? "portability.targetMineHint" : "portability.targetFamilyHint")}
            </p>
          </div>
        )}
        <div className="flex flex-wrap items-center gap-3">
          <input
            ref={input}
            type="file"
            accept=".homy"
            className="sr-only"
            aria-label={t("portability.chooseFile")}
            onChange={(e) => setFile(e.target.files?.[0] ?? null)}
          />
          <Button variant="outline" onClick={() => input.current?.click()}>
            <FileDown />
            {file ? file.name : t("portability.chooseFile")}
          </Button>
          <Button
            disabled={!file || importing.isPending}
            onClick={() =>
              file &&
              importing.mutate(
                { file, target: manager ? target : "mine" },
                {
                  onSuccess: () => {
                    toast.success(t("portability.importStarted"));
                    setFile(null);
                    if (input.current) input.current.value = "";
                  },
                  onError: (e) => toast.error(errorMessage(e, t)),
                },
              )
            }
          >
            {t("portability.import")}
          </Button>
        </div>
        {p && (
          <div className="grid gap-1" role="status">
            <p className="text-sm text-muted-foreground">
              {t(p.step === "hashing" ? "portability.reading" : "portability.sending", {
                done: formatBytes(p.done, i18n.language),
                total: formatBytes(p.total, i18n.language),
              })}
            </p>
            <div className="h-1.5 overflow-hidden rounded-full bg-secondary">
              <div
                className="h-full bg-primary transition-[width]"
                style={{ width: `${p.total ? (100 * p.done) / p.total : 0}%` }}
              />
            </div>
          </div>
        )}
        {imports.length > 0 && (
          <ul className="divide-y divide-border" aria-label={t("portability.imports")}>
            {imports.map((i) => (
              <ImportRow key={i.id} imp={i} />
            ))}
          </ul>
        )}
      </div>
    </Section>
  );
}

/** Once an import is done, every list may have new items: refetch them all. */
function useEverythingAfterImports(imports: DataImport[]) {
  const qc = useQueryClient();
  const seen = useRef<Set<string> | null>(null);
  useEffect(() => {
    const done = new Set(imports.filter((i) => i.status === "done").map((i) => i.id));
    if (seen.current && [...done].some((id) => !seen.current?.has(id))) qc.invalidateQueries();
    seen.current = done;
  }, [imports, qc]);
}

function ImportRow({ imp }: { imp: DataImport }) {
  const { t, i18n } = useTranslation();
  const summary = imp.summary as ImportSummary;
  const counts = Object.entries(summary.imported ?? {}).filter(([, n]) => n > 0);
  const skipped = skippedCount(summary);
  const waiting = summary.waiting ?? 0;
  return (
    <li className="grid gap-1 py-3">
      <p className="truncate">
        {imp.filename}
        <span className="text-muted-foreground">
          {" · "}
          {formatDate(imp.created_at, i18n.language)}
        </span>
      </p>
      <p className="text-sm text-muted-foreground">
        {imp.status === "failed"
          ? t("portability.importFailed", { error: imp.error ?? "" })
          : imp.status === "done"
            ? counts.length === 0 && waiting === 0
              ? t("portability.importedNothing")
              : counts
                  .map(([table, n]) =>
                    t(`portability.tables.${table}`, { count: n, defaultValue: `${n} ${table}` }),
                  )
                  .join(", ")
            : t("portability.importing")}
      </p>
      {waiting > 0 && (
        <p className="text-sm text-muted-foreground">
          {t("portability.waiting", { count: waiting })}
        </p>
      )}
      {skipped > 0 && (
        <p className="text-sm text-muted-foreground">
          {t("portability.skipped", { count: skipped })}
        </p>
      )}
    </li>
  );
}
