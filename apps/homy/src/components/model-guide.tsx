import {
  type AiCapability,
  type AiSettings,
  formatBytes,
  type LocalModel,
  type ModelGroupId,
  type ModelScore,
  modelRating,
  readingSeconds,
  scoresFor,
} from "@homy/core";
import { Cpu, Scale } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { cn } from "@/lib/utils";

/** What the guide says of a model; both pages have it, one with more. */
export type GuideModel = Pick<
  LocalModel,
  "id" | "name" | "size" | "default_for" | "language" | "tests"
>;

/** What this server runs models with: "Apple M3 Pro, 36 GB of memory, its graphics processor". */
export function useHardwareLine() {
  const { t, i18n } = useTranslation();
  return ({ cpu, memory, gpu }: AiSettings["hardware"]) => {
    // Memory is sold in powers of two: a 16 GB server says 16 GB.
    const gb = (bytes: number) =>
      t("ai.language.gb", {
        n: Math.max(1, Math.round(bytes / 2 ** 30)).toLocaleString(i18n.language),
      });
    const parts = [
      cpu || t("ai.language.unknownCpu"),
      t("ai.language.memory", { size: gb(memory) }),
      !gpu
        ? t("ai.language.noGpu")
        : gpu.memory
          ? t("ai.language.gpu", { name: gpu.name, size: gb(gpu.memory) })
          : t("ai.language.ownGpu"),
    ];
    return parts.join(" · ");
  };
}

/** The server's hardware, and what follows from it. */
export function HardwareNote({
  hardware,
  extra,
  children,
}: {
  hardware: AiSettings["hardware"];
  /** One more fact, after the hardware. */
  extra?: string | null;
  children?: ReactNode;
}) {
  const { t } = useTranslation();
  const line = useHardwareLine();
  return (
    <div className="flex items-start gap-3 text-sm">
      <Cpu className="mt-0.5 size-4 shrink-0 text-muted-foreground" aria-hidden />
      <div className="grid gap-1">
        <p>{[line(hardware), extra].filter(Boolean).join(" · ")}</p>
        {children}
        {hardware.mac_container && (
          <p className="text-muted-foreground">{t("ai.language.macContainer")}</p>
        )}
      </div>
    </div>
  );
}

/** When to choose a model, in a sentence, for the models Homy knows. */
export function useModelAdvice() {
  const { t, i18n } = useTranslation();
  return (id: string): string | null =>
    i18n.exists(`models.about.${id}`) ? t(`models.about.${id}`) : null;
}

const BARS = ["weak", "fair", "good", "excellent"] as const;

/** A rating at a glance, beside its word: one bar for weak, four for excellent. */
function RatingBars({ rating }: { rating: ReturnType<typeof modelRating> }) {
  const level = BARS.indexOf(rating);
  return (
    <span aria-hidden className="flex gap-0.5">
      {BARS.map((b, i) => (
        <span
          key={b}
          className={cn(
            "h-1.5 w-3 rounded-full",
            i <= level ? "bg-foreground" : "bg-foreground/15",
          )}
        />
      ))}
    </span>
  );
}

/** How a model did in Homy's tests, in words. Spans only: it also sits in a button. */
export function ModelRatings({
  model,
  capability,
}: {
  model: Pick<GuideModel, "tests">;
  /** What it is being chosen for: that comes first, and is said when it was never scored. */
  capability?: AiCapability;
}) {
  const { t } = useTranslation();
  const { scores, scored } = scoresFor(model, capability);
  if (!scores.length && !capability) return null;
  return (
    <span className="grid grid-cols-[repeat(auto-fill,minmax(min(100%,19rem),1fr))] gap-x-10 gap-y-1.5">
      {capability && !scored && (
        <span className="text-muted-foreground">{t("models.unscored")}</span>
      )}
      {scores.map((s) => (
        <span key={s.task} className="flex items-start justify-between gap-3 text-muted-foreground">
          <span>{t(`models.tasks.${s.task}`)}</span>{" "}
          <span className="flex shrink-0 items-center gap-2 font-medium text-foreground">
            <RatingBars rating={modelRating(s)} />
            {/* As wide as the longest word, so that the bars stand in line. */}
            <span className="w-18">{t(`models.rating.${modelRating(s)}`)}</span>
          </span>
        </span>
      ))}
    </span>
  );
}

const NOTES: Partial<Record<ModelGroupId, string>> = {
  language: "models.compare.noteLanguage",
  photos: "models.compare.notePhotos",
  faces: "models.compare.noteFaces",
};

/** Opens the numbers behind the ratings, side by side. Nothing when there is nothing to compare. */
export function ModelCompare({
  group,
  models,
  ...dialog
}: {
  group: ModelGroupId;
  models: GuideModel[];
  /** For a dialog it opens above, which has to know (see `ModelPicker`). */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
}) {
  const { t, i18n } = useTranslation();
  if (models.filter((m) => m.tests?.scores?.length).length < 2) return null;
  const title = t(`models.groups.${group}`);
  const bytes = (n: number) => formatBytes(n, i18n.language);
  const seconds = (n: number) => n.toLocaleString(i18n.language);
  const value = (s: ModelScore) =>
    s.of >= 100
      ? (s.right / s.of).toLocaleString(i18n.language, {
          style: "percent",
          maximumFractionDigits: 1,
        })
      : t("models.compare.score", { right: s.right, of: s.of });

  const bill = (m: GuideModel) => {
    const here = m.language && readingSeconds(m.language);
    if (here) return t("models.compare.billHere", { value: `${seconds(here)} s` });
    const [min, max] = m.tests?.bill_seconds ?? [];
    if (min == null || max == null) return t("models.compare.none");
    const range = min === max ? seconds(min) : `${seconds(min)}–${seconds(max)}`;
    return t("models.compare.billTest", { value: `${range} s` });
  };
  const tasks = [...new Set(models.flatMap((m) => (m.tests?.scores ?? []).map((s) => s.task)))];
  const rows: { key: string; label: string; cell: (m: GuideModel) => ReactNode }[] = tasks.map(
    (task) => ({
      key: task,
      label: t(`models.tasks.${task}`),
      cell: (m) => {
        const s = m.tests?.scores?.find((x) => x.task === task);
        if (!s) return <span className="text-muted-foreground">{t("models.compare.none")}</span>;
        return (
          <>
            <span className="font-medium">{t(`models.rating.${modelRating(s)}`)}</span>{" "}
            <span className="text-muted-foreground">{value(s)}</span>
          </>
        );
      },
    }),
  );
  const language = models.some((m) => m.language);
  if (language) rows.push({ key: "bill", label: t("models.compare.bill"), cell: bill });
  rows.push({ key: "size", label: t("models.compare.size"), cell: (m) => bytes(m.size) });
  if (language)
    rows.push(
      {
        key: "memory",
        label: t("models.compare.memory"),
        cell: (m) => m.language && bytes(m.language.memory),
      },
      {
        key: "fit",
        label: t("models.compare.fit"),
        cell: (m) =>
          m.language && t(`ai.language.fit.${m.language.fit}`, { size: bytes(m.language.needs) }),
      },
    );

  return (
    <Dialog {...dialog}>
      <DialogTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="rounded-full"
          aria-label={t("models.compare.openFor", { group: title })}
        >
          <Scale />
          {t("models.compare.open")}
        </Button>
      </DialogTrigger>
      <DialogContent size="3xl">
        <DialogHeader>
          <DialogTitle>{t("models.compare.title", { group: title })}</DialogTitle>
          <DialogDescription>{t("models.compare.hint")}</DialogDescription>
        </DialogHeader>
        {/* The keyboard scrolls it. */}
        <DialogBody className="text-sm" tabIndex={0}>
          <table className="hidden w-full table-fixed sm:table">
            <thead>
              <tr className="border-b">
                <td className="w-1/5" />
                {models.map((m) => (
                  <th key={m.id} scope="col" className="px-2 pb-3 text-left font-medium">
                    {m.name}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {rows.map((r) => (
                <tr key={r.key}>
                  <th
                    scope="row"
                    className="py-3 pr-2 text-left align-top font-normal text-muted-foreground"
                  >
                    {r.label}
                  </th>
                  {models.map((m) => (
                    <td key={m.id} className="px-2 py-3 align-top tabular-nums">
                      {r.cell(m)}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
          {/* On a phone, one model after the other. */}
          <div className="grid gap-6 sm:hidden">
            {models.map((m) => (
              <section key={m.id} aria-label={m.name}>
                <h3 className="font-medium">{m.name}</h3>
                <dl className="mt-1 divide-y divide-border">
                  {rows.map((r) => (
                    <div key={r.key} className="flex justify-between gap-4 py-2">
                      <dt className="text-muted-foreground">{r.label}</dt>
                      <dd className="text-right tabular-nums">{r.cell(m)}</dd>
                    </div>
                  ))}
                </dl>
              </section>
            ))}
          </div>
          {NOTES[group] && <p className="mt-5 text-muted-foreground">{t(NOTES[group])}</p>}
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}
