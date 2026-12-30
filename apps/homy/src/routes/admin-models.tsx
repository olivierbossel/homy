import {
  formatBytes,
  type LocalModel,
  type ModelGroup,
  modelGroups,
  type Schemas,
  serverAdvice,
  useDeleteModel,
  useDownloadModel,
  useLocalModels,
  useTestModel,
} from "@homy/core";
import { Download, Loader2, PlugZap, RotateCcw, Trash2, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { type ItemActions, ItemMenu, ItemMenuButton } from "@/components/item-menu";
import { HardwareNote, ModelCompare, ModelRatings, useModelAdvice } from "@/components/model-guide";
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
    <div className="grid max-w-3xl grid-cols-[minmax(0,1fr)] gap-(--gutter)">
      {data && <ServerPanel data={data} />}
      <section className="grid grid-cols-[minmax(0,1fr)] gap-(--gutter)">
        <div className="mt-4 px-(--panel-pad)">
          <div className="flex flex-wrap items-baseline justify-between gap-2">
            <h2 className="text-lg font-medium">{t("models.title")}</h2>
            {data && (
              <span className="text-sm text-muted-foreground tabular-nums">
                {t("models.disk", { size: formatBytes(data.disk_bytes, i18n.language) })}
              </span>
            )}
          </div>
          <p className="mt-1 max-w-prose text-sm text-muted-foreground">{t("models.hint")}</p>
        </div>
        {!data ? (
          <>
            <Skeleton className="h-40" />
            <Skeleton className="h-40" />
          </>
        ) : (
          modelGroups(data.models).map((g) => (
            <GroupPanel key={g.id} group={g} onDelete={setDeleting} />
          ))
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
    </div>
  );
}

/** What this server has, and the one thing worth downloading for it. */
function ServerPanel({ data }: { data: Schemas["ModelsOverview"] }) {
  const { t, i18n } = useTranslation();
  const download = useDownloadModel();
  const bytes = (n: number) => formatBytes(n, i18n.language);
  const advice = serverAdvice(data.models, data.hardware);
  const get = (m: LocalModel) => (
    <Button
      className="mt-2 justify-self-start rounded-full px-6"
      disabled={download.isPending}
      onClick={() => download.mutate(m.id, { onError: (e) => toast.error(errorMessage(e, t)) })}
    >
      {download.isPending ? <Loader2 className="animate-spin" /> : <Download />}
      {t("models.advice.get", { name: m.name, size: bytes(m.size) })}
    </Button>
  );
  const say = (title: string, ...lines: string[]) => (
    <>
      <p className="font-medium">{title}</p>
      {lines.map((l) => (
        <p key={l} className="max-w-prose text-sm text-muted-foreground">
          {l}
        </p>
      ))}
    </>
  );
  return (
    <section className="panel grid gap-5 p-(--panel-pad)" aria-label={t("models.advice.title")}>
      <h2 className="text-lg font-medium">{t("models.advice.title")}</h2>
      <HardwareNote
        hardware={data.hardware}
        extra={
          data.disk_free == null ? null : t("models.advice.disk", { size: bytes(data.disk_free) })
        }
      />
      {advice && (
        <div className="grid gap-1" role="status">
          {advice.kind === "unsupported" &&
            say(
              t("models.advice.unsupported"),
              t("models.advice.unsupportedWhy", { why: advice.why }),
            )}
          {advice.kind === "too_small" &&
            say(
              t("models.advice.tooSmall"),
              t("models.advice.tooSmallWhy", { size: bytes(advice.needs) }),
            )}
          {advice.kind === "downloading" &&
            say(
              t("models.advice.downloading", { name: advice.model.name }),
              t("models.advice.optional"),
            )}
          {advice.kind === "download" && (
            <>
              {say(
                t("models.advice.download", { name: advice.model.name }),
                t("models.advice.downloadWhy"),
                t("models.advice.optional"),
              )}
              {get(advice.model)}
            </>
          )}
          {advice.kind === "ready" && (
            <>
              {say(
                t("models.advice.ready", { name: advice.model.name }),
                advice.better
                  ? t("models.advice.better", { name: advice.better.name })
                  : t("models.advice.readyWhy"),
              )}
              {advice.better && get(advice.better)}
            </>
          )}
        </div>
      )}
    </section>
  );
}

/** What one use needs: whether something is left to do, and the models that can do it. */
function GroupPanel({
  group: g,
  onDelete,
}: {
  group: ModelGroup<LocalModel>;
  onDelete: (model: LocalModel) => void;
}) {
  const { t } = useTranslation();
  // The line under the title says what they do; a model only repeats it when it does less or more.
  const differ = new Set(g.models.map((m) => [...m.capabilities].sort().join())).size > 1;
  return (
    <section className="panel p-(--panel-pad)" aria-label={t(`models.groups.${g.id}`)}>
      <div className="flex flex-wrap items-start justify-between gap-x-4 gap-y-2">
        <div className="min-w-0 flex-1 basis-60">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
            <h3 className="text-lg font-medium">{t(`models.groups.${g.id}`)}</h3>
            <p className="flex items-center gap-2 text-sm">
              <span
                aria-hidden
                className={`size-2 shrink-0 rounded-full ${g.state === "ready" ? "bg-success" : "bg-muted-foreground"}`}
              />
              {t(`models.states.${g.state}`)}
            </p>
          </div>
          <p className="mt-1 text-sm text-muted-foreground">{t(`models.groupHints.${g.id}`)}</p>
        </div>
        <ModelCompare group={g.id} models={g.models} />
      </div>
      <ul className="mt-5 grid divide-y divide-border border-t border-border">
        {g.models.map((m) => (
          <ModelRow key={m.id} model={m} showUses={differ} onDelete={() => onDelete(m)} />
        ))}
      </ul>
    </section>
  );
}

function ModelRow({
  model: m,
  showUses,
  onDelete,
}: {
  model: LocalModel;
  /** Say what it does: the others of its group do something else. */
  showUses: boolean;
  onDelete: () => void;
}) {
  const { t, i18n } = useTranslation();
  const download = useDownloadModel();
  const cancel = useDeleteModel();
  const test = useTestModel();
  const about = useModelAdvice()(m.id);
  const bytes = (n: number) => formatBytes(n, i18n.language);
  const pct = m.size ? Math.round((m.bytes_done / m.size) * 100) : 0;
  const failed = (e: unknown) => toast.error(errorMessage(e, t));
  const start = () => download.mutate(m.id, { onError: failed });
  const stop = () => cancel.mutate(m.id, { onError: failed });
  const tryIt = () => {
    // The menu it starts from has closed: this says that it is under way.
    const id = toast.loading(t("models.testing", { name: m.name }));
    test.mutate(m.id, {
      onSuccess: (r) =>
        r.ok
          ? toast.success(t("models.testOk", { target: r.target, ms: r.latency_ms }), { id })
          : toast.error(t("models.testFailed", { target: r.target, error: r.error ?? "" }), { id }),
      onError: (e) => toast.error(errorMessage(e, t), { id }),
    });
  };
  const ready = m.status === "ready";
  const busy = m.status === "downloading";
  const again = m.status === "failed";
  const tooBig = m.language?.fit === "too_big";
  const actions: ItemActions = [
    ready && {
      label: t("models.test"),
      icon: PlugZap,
      disabled: test.isPending,
      onSelect: tryIt,
    },
    ready && {
      label: t("models.delete"),
      icon: Trash2,
      destructive: true,
      separated: true,
      onSelect: onDelete,
    },
    busy && {
      label: t("ai.language.cancel"),
      icon: X,
      disabled: cancel.isPending,
      onSelect: stop,
    },
    !ready &&
      !busy && {
        label: again ? t("models.retry") : t("models.download"),
        icon: again ? RotateCcw : Download,
        disabled: download.isPending || tooBig,
        onSelect: start,
      },
  ];
  const facts = [
    ...(ready ? [t("models.ready"), bytes(m.size)] : [t("models.size", { size: bytes(m.size) })]),
    m.language && t("ai.language.uses", { size: bytes(m.language.memory) }),
    m.households > 0 && t("models.usedBy", { count: m.households }),
  ].filter(Boolean);

  return (
    <ItemMenu actions={actions}>
      <li className="grid gap-3 py-5 last:pb-0">
        <div className="flex flex-wrap items-start gap-x-4 gap-y-3">
          <div className="min-w-0 flex-1 basis-60">
            <div className="flex flex-wrap items-center gap-2">
              <h4 className="font-medium">{m.name}</h4>
              {m.language && (
                <Badge
                  variant={m.language.fit === "recommended" ? "default" : "secondary"}
                  className="rounded-full"
                >
                  {t(`ai.language.fit.${m.language.fit}`, { size: bytes(m.language.needs) })}
                </Badge>
              )}
              {m.default_for.length > 0 && (
                <Badge className="rounded-full">{t("models.byDefault")}</Badge>
              )}
              {!m.commercial_use && (
                <Badge variant="outline" className="rounded-full">
                  {t("models.nonCommercial")}
                </Badge>
              )}
            </div>
            <p className="mt-1 max-w-prose text-sm text-muted-foreground">
              {about ?? m.description}
            </p>
          </div>
          {ready ? (
            <ItemMenuButton actions={actions} label={t("models.actions", { name: m.name })} />
          ) : busy ? (
            <Button
              variant="ghost"
              className="rounded-full"
              disabled={cancel.isPending}
              onClick={stop}
            >
              <X />
              {t("ai.language.cancel")}
            </Button>
          ) : (
            <Button
              variant="outline"
              className="rounded-full"
              disabled={download.isPending || tooBig}
              onClick={start}
            >
              {download.isPending ? (
                <Loader2 className="animate-spin" />
              ) : again ? (
                <RotateCcw />
              ) : (
                <Download />
              )}
              {again ? t("models.retry") : t("models.download")}
            </Button>
          )}
        </div>
        <div className="text-sm empty:hidden">
          <ModelRatings model={m} />
        </div>
        {showUses && (
          <p className="text-sm text-muted-foreground">
            {t("models.does", {
              uses: m.capabilities.map((c) => t(`models.capabilities.${c}`)).join(", "),
            })}
          </p>
        )}
        <p className="text-xs text-muted-foreground tabular-nums">
          {facts.join(" · ")}
          {" · "}
          <a
            href={m.license_url || m.source}
            target="_blank"
            rel="noreferrer"
            className="relative underline-offset-2 after:absolute after:-inset-3 hover:underline"
          >
            {t("models.license", { license: m.license })}
          </a>
        </p>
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
    </ItemMenu>
  );
}
