import {
  formatBytes,
  type LocalModel,
  useDeleteModel,
  useDownloadModel,
  useLocalModels,
  useTestModel,
} from "@homy/core";
import { Download, Loader2, PlugZap, RotateCcw, Trash2, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import { errorMessage } from "@/lib/errors";

/** Installation → Models: open models this server downloads and runs. */
export function ModelsPanel() {
  const { t, i18n } = useTranslation();
  const models = useLocalModels();
  const [deleting, setDeleting] = useState<LocalModel | null>(null);
  const remove = useDeleteModel();
  const data = models.data;
  return (
    <section className="panel max-w-3xl p-6 sm:p-8">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <h2 className="text-lg font-medium">{t("models.title")}</h2>
        {data && (
          <span className="text-sm text-muted-foreground tabular-nums">
            {t("models.disk", { size: formatBytes(data.disk_bytes, i18n.language) })}
          </span>
        )}
      </div>
      <p className="mt-1 max-w-prose text-sm text-muted-foreground">{t("models.hint")}</p>
      {!data ? (
        <div className="mt-6 grid gap-3">
          <Skeleton className="h-20" />
          <Skeleton className="h-20" />
        </div>
      ) : (
        <ul className="mt-6 grid divide-y divide-border">
          {data.models.map((m) => (
            <ModelRow key={m.id} model={m} onDelete={() => setDeleting(m)} />
          ))}
        </ul>
      )}
      <Dialog open={!!deleting} onOpenChange={(o) => !o && setDeleting(null)}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("models.deleteTitle", { name: deleting?.name ?? "" })}</DialogTitle>
            <DialogDescription>
              {deleting?.households
                ? t("models.deleteHint", { count: deleting.households })
                : t("models.deleteHintUnused")}
              {deleting?.default_for.length ? ` ${t("models.deleteHintDefault")}` : ""}
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button variant="ghost" className="rounded-full" onClick={() => setDeleting(null)}>
              {t("ai.cancel")}
            </Button>
            <Button
              variant="destructive"
              className="rounded-full"
              disabled={remove.isPending}
              onClick={() =>
                deleting &&
                remove.mutate(deleting.id, {
                  onSuccess: () => {
                    toast.success(t("models.deleted", { name: deleting.name }));
                    setDeleting(null);
                  },
                  onError: (e) => toast.error(errorMessage(e, t)),
                })
              }
            >
              {t("models.delete")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </section>
  );
}

function ModelRow({ model: m, onDelete }: { model: LocalModel; onDelete: () => void }) {
  const { t, i18n } = useTranslation();
  const download = useDownloadModel();
  const cancel = useDeleteModel();
  const test = useTestModel();
  const bytes = (n: number) => formatBytes(n, i18n.language);
  const pct = m.size ? Math.round((m.bytes_done / m.size) * 100) : 0;
  const start = () => download.mutate(m.id, { onError: (e) => toast.error(errorMessage(e, t)) });

  return (
    <li className="grid gap-3 py-5 first:pt-0 last:pb-0">
      <div className="flex flex-wrap items-start gap-3">
        <div className="min-w-0 flex-1">
          <h3 className="text-sm font-medium">{m.name}</h3>
          <p className="mt-1 text-sm text-muted-foreground">{m.description}</p>
        </div>
        <div className="flex shrink-0 gap-1">
          {m.status === "ready" ? (
            <>
              <Button
                variant="ghost"
                className="rounded-full"
                disabled={test.isPending}
                onClick={() =>
                  test.mutate(m.id, {
                    onSuccess: (r) =>
                      r.ok
                        ? toast.success(t("models.testOk", { target: r.target, ms: r.latency_ms }))
                        : toast.error(
                            t("models.testFailed", { target: r.target, error: r.error ?? "" }),
                          ),
                    onError: (e) => toast.error(errorMessage(e, t)),
                  })
                }
              >
                {test.isPending ? <Loader2 className="animate-spin" /> : <PlugZap />}
                {t("models.test")}
              </Button>
              <Button
                variant="ghost"
                size="icon"
                className="rounded-full"
                aria-label={`${t("models.delete")} ${m.name}`}
                onClick={onDelete}
              >
                <Trash2 />
              </Button>
            </>
          ) : m.status === "downloading" ? (
            <Button
              variant="ghost"
              className="rounded-full"
              disabled={cancel.isPending}
              onClick={() =>
                cancel.mutate(m.id, { onError: (e) => toast.error(errorMessage(e, t)) })
              }
            >
              <X />
              {t("ai.language.cancel")}
            </Button>
          ) : (
            <Button
              variant="outline"
              className="rounded-full"
              disabled={download.isPending || m.language?.fit === "too_big"}
              onClick={start}
            >
              {download.isPending ? (
                <Loader2 className="animate-spin" />
              ) : m.status === "failed" ? (
                <RotateCcw />
              ) : (
                <Download />
              )}
              {m.status === "failed" ? t("models.retry") : t("models.download")}
            </Button>
          )}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
        {m.capabilities.map((c) => (
          <Badge key={c} variant="secondary" className="rounded-full">
            {t(`models.capabilities.${c}`)}
          </Badge>
        ))}
        {m.language && (
          <Badge variant="outline" className="rounded-full">
            {t(`ai.language.fit.${m.language.fit}`, { size: bytes(m.language.needs) })}
          </Badge>
        )}
        {!m.commercial_use && (
          <Badge variant="outline" className="rounded-full">
            {t("models.nonCommercial")}
          </Badge>
        )}
        <span className="tabular-nums">
          {m.status === "ready" ? t("models.ready") : t("models.size", { size: bytes(m.size) })}
        </span>
        {m.language && <span>· {t("ai.language.uses", { size: bytes(m.language.memory) })}</span>}
        {m.households > 0 && <span>· {t("models.usedBy", { count: m.households })}</span>}
        <a
          href={m.license_url || m.source}
          target="_blank"
          rel="noreferrer"
          className="underline-offset-2 hover:underline"
        >
          · {t("models.license", { license: m.license })}
        </a>
      </div>
      {m.status === "downloading" && (
        <div className="grid gap-1.5">
          <div
            role="progressbar"
            aria-label={m.name}
            aria-valuenow={pct}
            aria-valuemin={0}
            aria-valuemax={100}
            className="h-1.5 overflow-hidden rounded-full bg-secondary"
          >
            <div
              className="h-full rounded-full bg-primary transition-[width]"
              style={{ width: `${pct}%` }}
            />
          </div>
          <p className="text-xs text-muted-foreground tabular-nums">
            {t("models.downloading", { done: bytes(m.bytes_done), total: bytes(m.size) })}
          </p>
        </div>
      )}
      {m.status === "failed" && m.error && (
        <p className="text-sm text-destructive">{t("models.failed", { error: m.error })}</p>
      )}
    </li>
  );
}
