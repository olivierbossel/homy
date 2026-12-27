import {
  type Photo,
  type PhotoList,
  type PhotoPreferences,
  sectionLabel,
  timelineDates,
  timelineLayout,
  timelineSectionAt,
  timelineTop,
  timelineWindow,
} from "@homy/core";
import {
  type ReactNode,
  type Ref,
  useEffect,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import { useMedia } from "@/lib/media";

/** Columns on a phone, from 640px and from 1024px, and the gap, for each size of thumbnails. */
const GRID: Record<PhotoPreferences["grid"], { columns: [number, number, number]; gap: number }> = {
  small: { columns: [4, 6, 8], gap: 4 },
  medium: { columns: [3, 4, 6], gap: 6 },
  large: { columns: [2, 3, 4], gap: 8 },
};
/** The height of a section's title (`h-8`) and the room between sections. */
const HEADING = 32;
const BETWEEN = 24;
/** What the page's bar takes at the top of the window, with some room. */
const BAR = 84;
/** The part of the timeline to render moves by steps, not on every pixel. */
const STEP = 200;

export interface TimelineHandle {
  /** Scroll to a photo and give it focus. */
  goTo: (index: number) => void;
}

export function useGrid(size: PhotoPreferences["grid"] = "medium") {
  const sm = useMedia("(min-width: 40rem)");
  const lg = useMedia("(min-width: 64rem)");
  const { columns, gap } = GRID[size];
  return { columns: columns[lg ? 2 : sm ? 1 : 0], gap };
}

/**
 * Photos by date, however many there are. Every section takes its full height at once, so the
 * scrollbar is right from the start; only the rows near the screen are rendered and loaded.
 */
export function Timeline({
  photos,
  size,
  label,
  children,
  onPlace,
  ref,
}: {
  photos: PhotoList;
  size?: PhotoPreferences["grid"];
  /** The name of a section without a date (search results). */
  label: string;
  /** A photo's `li`. */
  children: (photo: Photo, index: number) => ReactNode;
  /** The section at the top of the window. */
  onPlace: (key: string) => void;
  ref?: Ref<TimelineHandle>;
}) {
  const { i18n } = useTranslation();
  const { columns, gap } = useGrid(size);
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const [view, setView] = useState<[number, number]>([0, 0]);
  const { sections, ensure } = photos;
  const layout = useMemo(
    () => timelineLayout(sections, { columns, gap, width, heading: HEADING, between: BETWEEN }),
    [sections, columns, gap, width],
  );

  // Before the first paint, then as the window scrolls and the page changes size.
  const place = useRef(onPlace);
  place.current = onPlace;
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    let frame = 0;
    const look = () => {
      frame = 0;
      const { top, width: w } = el.getBoundingClientRect();
      const screen = window.innerHeight;
      const from = Math.floor((-top - screen) / STEP) * STEP;
      const to = Math.ceil((-top + 2 * screen) / STEP) * STEP;
      setWidth(w);
      setView((v) => (v[0] === from && v[1] === to ? v : [from, to]));
      const at = timelineSectionAt(layout, BAR - top);
      if (at) place.current(at.key);
    };
    const later = () => {
      frame ||= requestAnimationFrame(look);
    };
    look();
    const size = new ResizeObserver(later);
    size.observe(el);
    // What is above the timeline can grow or shrink.
    if (el.parentElement) size.observe(el.parentElement);
    window.addEventListener("scroll", later, { passive: true });
    window.addEventListener("resize", later);
    return () => {
      cancelAnimationFrame(frame);
      size.disconnect();
      window.removeEventListener("scroll", later);
      window.removeEventListener("resize", later);
    };
  }, [layout]);

  const shown = width > 0 ? timelineWindow(layout, view[0], view[1]) : [];
  const from = shown[0]?.start ?? 0;
  const to = Math.max(from, (shown.at(-1)?.end ?? 1) - 1);
  // Load once scrolling settles: a fast scroll doesn't ask for everything it goes past.
  const first = useRef(true);
  useEffect(() => {
    if (!width) return;
    const id = setTimeout(() => ensure(from, to), first.current ? 0 : 100);
    first.current = false;
    return () => clearTimeout(id);
  }, [ensure, from, to, width]);

  // ---- focus: a photo to focus as soon as it is there, and the one that has it.
  const wanted = useRef<number | null>(null);
  const focused = useRef<number | null>(null);
  const goTo = (index: number, room = 0) => {
    const el = box.current;
    if (!el) return;
    wanted.current = index;
    const top = el.getBoundingClientRect().top + window.scrollY;
    window.scrollTo({ top: top + timelineTop(layout, index) - BAR - room, behavior: "instant" });
    focusWanted();
  };
  const focusWanted = () => {
    if (wanted.current == null) return;
    const el = box.current?.querySelector<HTMLElement>(
      `[data-index="${wanted.current}"] [data-arrow-item]`,
    );
    if (!el) return;
    wanted.current = null;
    el.focus({ preventScroll: true });
  };
  useImperativeHandle(ref, () => ({ goTo: (index) => goTo(index, HEADING) }));
  useEffect(() => {
    focusWanted();
    // The photo that had focus was scrolled away: the keyboard goes on from the timeline.
    if (
      focused.current != null &&
      document.activeElement === document.body &&
      !box.current?.querySelector(`[data-index="${focused.current}"]`)
    )
      box.current?.focus({ preventScroll: true });
  });

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: arrow keys between the photos in it
    <div
      ref={box}
      className="relative mb-24"
      style={{ height: layout.height }}
      data-arrow-nav
      data-focus-target
      tabIndex={-1}
      onFocus={(e) => {
        const at = (e.target as HTMLElement).closest<HTMLElement>("[data-index]");
        focused.current = at ? Number(at.dataset.index) : null;
      }}
      onBlur={(e) => {
        // Leaving for another control; a photo that is removed gives no `relatedTarget`.
        if (e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) focused.current = null;
      }}
      onKeyDown={(e) => {
        if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
        // Menus opened from a photo bubble here too.
        if (!e.currentTarget.contains(e.target as Node)) return;
        if (e.key === "Home" || e.key === "End") {
          e.preventDefault();
          goTo(e.key === "Home" ? 0 : photos.total - 1);
        } else if (e.key.startsWith("Arrow") && e.target === e.currentTarget) {
          e.preventDefault();
          const top = BAR - e.currentTarget.getBoundingClientRect().top;
          const [now] = timelineWindow(layout, top, top + layout.row);
          if (now) goTo(now.start);
        }
      }}
    >
      {shown.map((s) => {
        const title = s.key ? sectionLabel(s.key, i18n.language) : label;
        return (
          <section
            key={s.key || "results"}
            aria-label={title}
            className="absolute inset-x-0"
            style={{ top: s.top, height: s.height }}
          >
            {s.key && (
              <h2 className="h-8 px-2 text-sm font-medium text-muted-foreground first-letter:uppercase">
                {title}
              </h2>
            )}
            <ul
              className="grid content-start"
              style={{
                paddingTop: s.skip,
                gap,
                gridTemplateColumns: `repeat(${columns}, minmax(0, 1fr))`,
                gridAutoRows: layout.cell,
              }}
            >
              {Array.from({ length: s.end - s.start }, (_, i) => s.start + i).map((i) => {
                const photo = photos.photoAt(i);
                return photo ? (
                  children(photo, i)
                ) : (
                  <li key={`empty-${i}`} aria-hidden>
                    <Skeleton className="size-full rounded-xl" />
                  </li>
                );
              })}
            </ul>
          </section>
        );
      })}
    </div>
  );
}

/** Pick a month and go straight to its photos. */
export function DateDialog({
  photos,
  open,
  onOpenChange,
  onPick,
}: {
  photos: PhotoList;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onPick: (index: number) => void;
}) {
  const { t, i18n } = useTranslation();
  const picked = useRef<number | null>(null);
  const month = (key: string) =>
    key.length > 4
      ? new Date(Number(key.slice(0, 4)), Number(key.slice(5, 7)) - 1).toLocaleDateString(
          i18n.language,
          { month: "long" },
        )
      : key;
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        className="max-h-[80dvh] grid-rows-[auto_minmax(0,1fr)] sm:max-w-md"
        onCloseAutoFocus={(e) => {
          if (picked.current == null) return;
          // Focus goes to the first photo of the month, not back to the button.
          e.preventDefault();
          onPick(picked.current);
          picked.current = null;
        }}
      >
        <DialogHeader>
          <DialogTitle>{t("photos.goToDate")}</DialogTitle>
          <DialogDescription className="sr-only">{t("photos.goToDateHint")}</DialogDescription>
        </DialogHeader>
        <div className="-mx-2 grid content-start gap-5 overflow-y-auto px-2 pb-1">
          {timelineDates(photos.sections).map(({ year, months }) => (
            <section key={year} aria-label={year}>
              <h3 className="numeral mb-2 text-xl">{year}</h3>
              <ul className="grid grid-cols-2 gap-2 sm:grid-cols-3" data-arrow-nav>
                {months.map((m) => (
                  <li key={m.key}>
                    <Button
                      variant="secondary"
                      className="w-full justify-between px-4"
                      data-arrow-item
                      onClick={() => {
                        picked.current = m.index;
                        onOpenChange(false);
                      }}
                    >
                      <span className="truncate first-letter:uppercase">{month(m.key)}</span>
                      <span className="text-xs text-muted-foreground tabular-nums">
                        {m.count.toLocaleString(i18n.language)}
                      </span>
                    </Button>
                  </li>
                ))}
              </ul>
            </section>
          ))}
        </div>
      </DialogContent>
    </Dialog>
  );
}
