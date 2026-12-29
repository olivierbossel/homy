import {
  type DocumentDetail,
  useCurrentHousehold,
  useDeleteTranslation,
  useDocumentTranslation,
  useDocumentTranslations,
  useTranslateDocument,
} from "@homy/core";
import { Link } from "@tanstack/react-router";
import { Languages, Loader2, RotateCw, Trash2 } from "lucide-react";
import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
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

/**
 * A document's text in another language: the member's own, unless they pick another. `start`
 * translates it at once (from the document's menu).
 */
export function DocumentTranslation({ doc, start }: { doc: DocumentDetail; start: boolean }) {
  const { t, i18n } = useTranslation();
  const id = useId();
  const role = useCurrentHousehold()?.role;
  const list = useDocumentTranslations(doc.id).data;
  const translate = useTranslateDocument();
  const remove = useDeleteTranslation();
  const [picked, setPicked] = useState<string | null>(null);
  // Why it can't be translated is only said to who asks.
  const [asked, setAsked] = useState(false);

  const mine = i18n.language.slice(0, 2);
  const made = (code: string) => list?.items.some((x) => x.lang === code) ?? false;
  const lang = picked ?? (made(mine) ? mine : (list?.items[0]?.lang ?? mine));
  const exists = made(lang);
  const translation = useDocumentTranslation(doc.id, lang, exists).data;

  const names = useMemo(
    () => new Intl.DisplayNames([i18n.language], { type: "language" }),
    [i18n.language],
  );
  const languages = useMemo(
    () =>
      (list?.languages ?? [])
        .map((code) => ({ code, name: names.of(code) ?? code }))
        .sort((a, b) => a.name.localeCompare(b.name, i18n.language)),
    [list?.languages, names, i18n.language],
  );

  const ready = list?.access === "ready" && !!doc.content_text.trim();
  const { mutate } = translate;
  const ask = useCallback(
    (to: string, again = false) => {
      setAsked(true);
      setPicked(to);
      if (ready)
        mutate(
          { id: doc.id, lang: to, again },
          { onError: (e) => toast.error(errorMessage(e, t)) },
        );
    },
    [ready, mutate, doc.id, t],
  );

  const started = useRef(false);
  useEffect(() => {
    if (!start || !list || started.current) return;
    started.current = true;
    if (list.items.some((x) => x.lang === mine)) setPicked(mine);
    else ask(mine);
  }, [start, list, ask, mine]);

  if (!list) return null;
  const why = !doc.content_text.trim()
    ? t(doc.status === "pending" ? "docs.translation.reading" : "docs.translation.noText")
    : list.access === "ready"
      ? null
      : t(`docs.translation.access.${list.access}`);
  const manager = role === "owner" || role === "admin";
  const failed = translation?.status === "failed";

  return (
    <section
      aria-label={t("docs.translation.title")}
      className="grid grid-cols-[minmax(0,1fr)] gap-3"
    >
      <div className="flex flex-wrap items-center gap-2">
        <Label htmlFor={`${id}-lang`} className="w-full">
          {t("docs.translation.language")}
        </Label>
        <Select value={lang} onValueChange={setPicked}>
          <SelectTrigger id={`${id}-lang`} className="h-11 w-44 rounded-full px-4">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {languages.map((l) => (
              <SelectItem key={l.code} value={l.code}>
                {l.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {!exists && (
          <Button
            type="button"
            variant="outline"
            className="h-11 rounded-full px-5"
            disabled={translate.isPending}
            onClick={() => ask(lang)}
          >
            {translate.isPending ? <Loader2 className="animate-spin" /> : <Languages />}
            {t("docs.translation.translate")}
          </Button>
        )}
      </div>

      {asked && why && (
        <p role="status" className="text-sm text-muted-foreground">
          {why}{" "}
          {list.access === "not_set_up" &&
            (manager ? (
              <Link
                to="/household/$section"
                params={{ section: "ai" }}
                className="font-medium text-foreground underline underline-offset-4"
              >
                {t("docs.translation.setUp")}
              </Link>
            ) : (
              t("docs.translation.askManager")
            ))}
        </p>
      )}

      {translation && (
        <div className="grid grid-cols-[minmax(0,1fr)] gap-3 rounded-2xl bg-secondary/60 p-4">
          {translation.status === "pending" && (
            <p role="status" className="flex items-center gap-2 text-sm tabular-nums">
              <Loader2 className="size-4 animate-spin" aria-hidden />
              {t("docs.translation.progress", {
                part: Math.min(translation.done + 1, translation.total),
                total: translation.total,
              })}
            </p>
          )}
          {failed && <p className="text-sm">{t("docs.translation.failed")}</p>}
          {translation.outdated && <p className="text-sm">{t("docs.translation.outdated")}</p>}
          {translation.text && (
            <section
              // biome-ignore lint/a11y/noNoninteractiveTabindex: a long text is scrolled with the keyboard
              tabIndex={0}
              aria-label={t("docs.translation.text", { language: names.of(lang) ?? lang })}
              lang={lang}
              dir="auto"
              className="max-h-96 overflow-auto text-sm leading-relaxed whitespace-pre-wrap"
            >
              {translation.text}
            </section>
          )}
          {translation.status === "ready" && (
            <p className="text-sm text-muted-foreground">
              {translation.cut && `${t("docs.translation.cut")} `}
              {t("docs.translation.byAi")}
            </p>
          )}
          {translation.status !== "pending" && (
            <div className="flex flex-wrap gap-2">
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="rounded-full"
                disabled={translate.isPending}
                onClick={() => ask(lang, !failed)}
              >
                <RotateCw />
                {t(failed ? "docs.translation.retry" : "docs.translation.again")}
              </Button>
              <Button
                type="button"
                variant="destructive-ghost"
                size="sm"
                className="rounded-full"
                disabled={remove.isPending}
                onClick={() =>
                  remove.mutate(
                    { id: doc.id, lang },
                    {
                      onSuccess: () => setPicked(lang),
                      onError: (e) => toast.error(errorMessage(e, t)),
                    },
                  )
                }
              >
                <Trash2 />
                {t("docs.translation.delete")}
              </Button>
            </div>
          )}
        </div>
      )}
    </section>
  );
}
