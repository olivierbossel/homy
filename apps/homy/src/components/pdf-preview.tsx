import { type ReactNode, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Skeleton } from "@/components/ui/skeleton";
import { useSeen } from "@/lib/seen";
import { cn } from "@/lib/utils";
import { PageCanvas, viewOf } from "./editor/pdf/page";
import { type PageViewport, type PDFPageProxy, readPdf, TextLayer } from "./editor/pdf/read";

/**
 * What a PDF says and nothing else: its pages one under the other, as wide as there is room, without
 * the toolbar and the page list of the browser's own viewer. `fallback` is for a file it can't open
 * (one with a password).
 */
export default function PdfPreview({
  blob,
  className,
  fallback,
}: {
  blob: Blob;
  className?: string;
  fallback: ReactNode;
}) {
  const { t } = useTranslation();
  const [pages, setPages] = useState<PDFPageProxy[] | null>(null);
  const [failed, setFailed] = useState(false);
  const [width, setWidth] = useState(0);
  const box = useRef<HTMLElement>(null);

  useEffect(() => {
    let live = true;
    let close = () => {};
    setPages(null);
    setFailed(false);
    (async () => {
      const bytes = new Uint8Array(await blob.arrayBuffer());
      // Already gone: no reader is started for it.
      if (!live) return;
      const doc = await readPdf(bytes);
      // Once its pages have stopped drawing.
      close = () => void setTimeout(() => void doc.loadingTask.destroy());
      if (!live) return close();
      const all = await Promise.all(
        Array.from({ length: doc.numPages }, (_, i) => doc.getPage(i + 1)),
      );
      if (live) setPages(all);
    })().catch(() => live && setFailed(true));
    return () => {
      live = false;
      close();
    };
  }, [blob]);

  useEffect(() => {
    const el = box.current;
    if (!el || failed) return;
    const ro = new ResizeObserver(([e]) => setWidth(Math.floor(e?.contentRect.width ?? 0)));
    ro.observe(el);
    return () => ro.disconnect();
  }, [failed]);

  if (failed) return fallback;
  return (
    <section
      ref={box}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: the arrow keys scroll it
      tabIndex={0}
      aria-label={t("editor.preview")}
      aria-busy={!pages}
      className={cn(
        "h-[28rem] w-full overflow-x-hidden overflow-y-auto rounded-2xl border bg-white [scrollbar-gutter:stable]",
        className,
      )}
    >
      {pages && width > 0 ? (
        <div className="divide-y divide-neutral-200">
          {pages.map((p) => {
            const view = viewOf(p, 0, width / viewOf(p, 0, 1).width);
            return (
              <PageCanvas key={p.pageNumber} proxy={p} view={view} className="shadow-none">
                <Words proxy={p} view={view} />
              </PageCanvas>
            );
          })}
        </div>
      ) : (
        <Skeleton className="size-full rounded-none" />
      )}
    </section>
  );
}

/** The words of a page over its drawing, unseen: to select, copy and read aloud. */
function Words({ proxy, view }: { proxy: PDFPageProxy; view: PageViewport }) {
  const [ref, seen] = useSeen<HTMLDivElement>();
  const { scale } = view;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `view` is made again at each render
  useEffect(() => {
    const el = ref.current;
    if (!el || !seen) return;
    el.replaceChildren();
    el.style.setProperty("--total-scale-factor", String(scale));
    const layer = new TextLayer({
      textContentSource: proxy.streamTextContent(),
      container: el,
      viewport: view,
    });
    let live = true;
    layer.render().catch((e) => {
      if (live) throw e;
    });
    return () => {
      live = false;
      layer.cancel();
    };
  }, [seen, proxy, scale]);
  return <div ref={ref} className="pdf-words" />;
}
