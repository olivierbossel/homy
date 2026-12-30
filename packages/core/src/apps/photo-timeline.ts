import { type Schemas, unwrap } from "@homy/api-client";
import { useQueries, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useState } from "react";
import { useApi, useSession } from "../provider";
import { NOTHING_PICKED, selectItems } from "../selection";
import { useAppEnabled } from "./index";
import { type Photo, type PhotoFilters, photoKeys, photoSection } from "./photos";

export type PhotoGrouping = "day" | "month" | "year";
/** A part of the timeline: its key (see `sectionLabel`) and how many photos it has. */
export type TimelineSection = Pick<Schemas["PhotoSection"], "key" | "count">;

/** A photo and its position when it was seen there. */
export interface TimelinePlace {
  id: string;
  index: number;
}

/** Photos in order, of which only some are loaded. */
export interface PhotoList<T = Photo> {
  total: number;
  videos: number;
  sections: TimelineSection[];
  /** The photo at this position, once it is loaded. */
  photoAt: (index: number) => T | undefined;
  /** Load the photos from one position to another, for one of the places that show them. */
  ensure: (from: number, to: number, who?: "grid" | "viewer") => void;
  /** The photos from one to another, both included, those that aren't loaded too. */
  idsBetween: (from: TimelinePlace, to: TimelinePlace) => Promise<string[]>;
}

/** How many photos are loaded at a time. */
export const TIMELINE_PAGE = 100;
const PAGES_AT_ONCE = 4;

/** Photos that are all there already (search results, a shared album). */
export function loadedPhotos<T extends { id: string; kind: string }>(
  photos: T[],
  sections: TimelineSection[],
): PhotoList<T> {
  return {
    total: photos.length,
    videos: photos.filter((p) => p.kind === "video").length,
    sections,
    photoAt: (i) => photos[i],
    ensure: () => {},
    idsBetween: async (from, to) => {
      const ids = photos.map((p) => p.id);
      return selectItems(ids, { ...NOTHING_PICKED, anchor: from.id }, to.id, "range").selected;
    },
  };
}

/**
 * The photos between two, read page by page. Photos added or removed since move the others:
 * when the ends aren't where they were, `locate` says where they are now (null: gone).
 */
export async function photosBetween(
  from: TimelinePlace,
  to: TimelinePlace,
  page: (n: number) => Promise<{ id: string }[]>,
  locate: (id: string) => Promise<number | null>,
): Promise<string[]> {
  const read = async (a: number, b: number) => {
    const [low, high] = [Math.min(a, b), Math.max(a, b)];
    const first = Math.floor(low / TIMELINE_PAGE);
    const last = Math.floor(high / TIMELINE_PAGE);
    const ids: string[] = [];
    // A few at a time: a range can hold years of photos.
    for (let n = first; n <= last; n += PAGES_AT_ONCE) {
      const some = Array.from({ length: Math.min(PAGES_AT_ONCE, last - n + 1) }, (_, i) => n + i);
      for (const items of await Promise.all(some.map(page))) ids.push(...items.map((p) => p.id));
    }
    const start = first * TIMELINE_PAGE;
    const found = ids.slice(low - start, high - start + 1);
    const ends = a <= b ? [from.id, to.id] : [to.id, from.id];
    return found[0] === ends[0] && found.at(-1) === ends[1] ? found : null;
  };
  const there = await read(from.index, to.index);
  if (there) return there;
  const [a, b] = await Promise.all([locate(from.id), locate(to.id)]);
  if (a === null || b === null) return [to.id];
  const moved = await read(a, b);
  if (!moved) throw new Error("the photos changed while they were being selected");
  return moved;
}

/** The sections of photos that are in order of their dates. */
export function sectionsOf(
  photos: Parameters<typeof photoSection>[0][],
  grouping: PhotoGrouping,
): TimelineSection[] {
  const sections: TimelineSection[] = [];
  for (const p of photos) {
    const key = photoSection(p, grouping);
    const last = sections.at(-1);
    if (last?.key === key) last.count++;
    else sections.push({ key, count: 1 });
  }
  return sections;
}

const NO_RANGES: Record<string, [number, number]> = { grid: [0, 0] };

/**
 * The whole timeline, however long: its sections with their sizes first, then the photos of the
 * parts that are shown (`ensure`). Refreshes while thumbnails are being made.
 */
export function usePhotoTimeline(filters: Omit<PhotoFilters, "limit">, grouping: PhotoGrouping) {
  const api = useApi();
  const qc = useQueryClient();
  const hid = useSession((s) => s.householdId);
  const on = useAppEnabled("photos");
  const query = Object.fromEntries(
    Object.entries(filters).filter(([, v]) => v !== undefined && v !== ""),
  ) as PhotoFilters;
  const id = JSON.stringify([hid, query, grouping]);
  // The pages each place shows; another album or order starts again from the first photos.
  const [wanted, setWanted] = useState({ id, ranges: NO_RANGES });
  const ranges = wanted.id === id ? wanted.ranges : NO_RANGES;
  const pages = [
    ...new Set(
      Object.values(ranges).flatMap(([a, b]) => Array.from({ length: b - a + 1 }, (_, i) => a + i)),
    ),
  ];

  const page = (n: number) => ({
    queryKey: [...photoKeys.list(hid, query), "page", n],
    queryFn: async () =>
      unwrap(
        await api.GET("/api/photos", {
          params: { query: { ...query, limit: TIMELINE_PAGE, offset: n * TIMELINE_PAGE } },
        }),
      ),
  });
  const waiting = (items?: Photo[]) => !!items?.some((p) => p.status === "pending");
  const results = useQueries({
    queries: pages.map((n) => ({
      ...page(n),
      enabled: on,
      refetchInterval: (q: { state: { data?: { items: Photo[] } } }) =>
        waiting(q.state.data?.items) ? 2500 : (false as const),
    })),
  });

  // Days as this device sees them, like the dates shown on the photos.
  const tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const sections = useQuery({
    queryKey: [...photoKeys.all(hid), "sections", query, grouping, tz],
    enabled: on,
    queryFn: async () =>
      unwrap(
        await api.GET("/api/photos/sections", {
          params: { query: { ...query, group: grouping, tz } },
        }),
      ),
    // A photo moves to its own date once it has been read.
    refetchInterval: results.some((r) => waiting(r.data?.items)) ? 2500 : false,
  });

  const loaded = new Map(pages.map((n, i) => [n, results[i]?.data?.items]));
  const list = sections.data ?? [];
  const total = list.reduce((n, s) => n + s.count, 0);

  const ensure = useCallback<PhotoList["ensure"]>(
    (from, to, who = "grid") => {
      const a = Math.floor(Math.max(0, from) / TIMELINE_PAGE);
      const b = Math.max(a, Math.floor(to / TIMELINE_PAGE));
      setWanted((w) => {
        const now = w.id === id ? w.ranges : NO_RANGES;
        const old = now[who];
        if (w.id === id && old?.[0] === a && old[1] === b) return w;
        return { id, ranges: { ...now, [who]: [a, b] } };
      });
    },
    [id],
  );

  /** Where a photo is in the timeline; `index` is null when the timeline leaves it out. */
  const find = async (photoId: string): Promise<{ photo: Photo; index: number | null }> => {
    const photo = unwrap(await api.GET("/api/photos/{id}", { params: { path: { id: photoId } } }));
    const key = photoSection(photo, grouping);
    let start = 0;
    for (const s of list) {
      if (s.key === key) {
        const last = Math.floor((start + s.count - 1) / TIMELINE_PAGE);
        for (let n = Math.floor(start / TIMELINE_PAGE); n <= last; n++) {
          const { items } = await qc.fetchQuery({ ...page(n), staleTime: 30_000 });
          const i = items.findIndex((p) => p.id === photoId);
          if (i >= 0) return { photo, index: n * TIMELINE_PAGE + i };
        }
      }
      start += s.count;
    }
    return { photo, index: null };
  };

  return {
    ready: !!sections.data,
    isLoading: sections.isLoading,
    find,
    total,
    videos: list.reduce((n, s) => n + s.videos, 0),
    sections: list as TimelineSection[],
    photoAt: (i: number) => loaded.get(Math.floor(i / TIMELINE_PAGE))?.[i % TIMELINE_PAGE],
    ensure,
    idsBetween: (from: TimelinePlace, to: TimelinePlace) =>
      photosBetween(
        from,
        to,
        async (n) => (await qc.fetchQuery({ ...page(n), staleTime: 30_000 })).items,
        async (id) => (await find(id)).index,
      ),
  };
}

/** The months (or years) that have photos, by year, and where each starts in the timeline. */
export function timelineDates(sections: TimelineSection[]) {
  const years: { year: string; months: { key: string; count: number; index: number }[] }[] = [];
  let index = 0;
  for (const s of sections) {
    const year = s.key.slice(0, 4);
    const key = s.key.slice(0, 7);
    let y = years.at(-1);
    if (y?.year !== year) {
      y = { year, months: [] };
      years.push(y);
    }
    const m = y.months.at(-1);
    if (m?.key === key) m.count += s.count;
    else y.months.push({ key, count: s.count, index });
    index += s.count;
  }
  return years;
}

// ---------------------------------------------------------------- layout

export interface TimelineSizes {
  columns: number;
  /** The width available, in pixels. */
  width: number;
  gap: number;
  /** The height of a section's title, and the room between two sections. */
  heading: number;
  between: number;
}

export interface TimelineLayout {
  height: number;
  /** The side of a photo. */
  cell: number;
  /** From one row to the next. */
  row: number;
  columns: number;
  sections: {
    key: string;
    top: number;
    /** Where its first row starts. */
    body: number;
    height: number;
    /** The position of its first photo in the timeline. */
    from: number;
    count: number;
  }[];
}

/** Where every section goes, from the number of photos alone: nothing has to be loaded. */
export function timelineLayout(
  sections: TimelineSection[],
  { columns, width, gap, heading, between }: TimelineSizes,
): TimelineLayout {
  const cell = Math.max(0, (width - gap * (columns - 1)) / columns);
  const row = cell + gap;
  let top = 0;
  let from = 0;
  const placed = sections.map(({ key, count }) => {
    const head = key ? heading : 0;
    const rows = Math.ceil(count / columns);
    const height = head + Math.max(0, rows * row - gap);
    const s = { key, top, body: top + head, height, from, count };
    top += height + between;
    from += count;
    return s;
  });
  return { height: Math.max(0, top - between), cell, row, columns, sections: placed };
}

/** The sections between two heights, each with its photos on the rows between them. */
export function timelineWindow(layout: TimelineLayout, top: number, bottom: number) {
  const { row, columns } = layout;
  return layout.sections
    .filter((s) => s.top < bottom && s.top + s.height > top)
    .map((s) => {
      const rows = Math.ceil(s.count / columns);
      const first = Math.min(rows, Math.max(0, Math.floor((top - s.body) / row)));
      const last = Math.min(rows, Math.max(first, Math.ceil((bottom - s.body) / row)));
      return {
        ...s,
        /** The room of the rows above, which aren't rendered. */
        skip: first * row,
        start: s.from + first * columns,
        end: s.from + Math.min(s.count, last * columns),
      };
    });
}

/** How far down the photo at `index` is. */
export function timelineTop(layout: TimelineLayout, index: number): number {
  const s = layout.sections.findLast((x) => x.from <= index);
  return s ? s.body + Math.floor((index - s.from) / layout.columns) * layout.row : 0;
}

/** The section at a height, the one before it when it falls between two. */
export function timelineSectionAt(layout: TimelineLayout, y: number) {
  return layout.sections.findLast((s) => s.top <= y) ?? layout.sections[0];
}
