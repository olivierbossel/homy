// The command palette's index (built once, served as /search.json) and its ranking (in the browser).
// Pure functions, no Node or Astro imports: the palette's script bundles this file.
import type { Feature } from "./openapi";

export type Kind = "page" | "doc" | "api";
/**
 * One destination, with short keys to keep the JSON small. `u` is where it goes. `i` is a
 * Lucide icon (the kind's by default),
 * `m` an endpoint's method, `s` more words it is found by ("|" between phrases).
 */
export type Entry = {
  k: Kind;
  t: string;
  c?: string;
  u?: string;
  i?: string;
  m?: string;
  s?: string;
};
/**
 * An entry as /search.json stores it: a doc's headings (`h`: text, anchor) and an API feature's
 * endpoints (`o`: method, path, summary, operation id) inside it, so their page isn't repeated.
 */
export type Stored = Entry & { h?: [string, string][]; o?: [string, string, string, string][] };
export type Index = { icons: Record<string, string>; entries: Stored[] };

export const KINDS: { kind: Kind; label: string; icon: string; limit: number }[] = [
  { kind: "page", label: "Pages", icon: "House", limit: 6 },
  { kind: "doc", label: "Docs", icon: "BookOpen", limit: 6 },
  { kind: "api", label: "API", icon: "Braces", limit: 8 },
];

export type Page = {
  title: string;
  url: string;
  context?: string;
  icon?: string;
  keywords?: string;
};
export type DocPage = Page & { headings: { depth: number; slug: string; text: string }[] };

/** An endpoint's path as the reference shows it, without the common prefix. */
export const shortPath = (path: string) => path.replace(/^\/api(?=\/)/, "");
const sentence = (text: string) => text.trim().replace(/\.$/, "");

/** Every destination: pages, the docs and their headings, the API and its endpoints. */
export function buildIndex(input: { pages: Page[]; docs: DocPage[]; api: Feature[] }): Stored[] {
  const page = (p: Page, k: Kind): Stored => ({
    k,
    t: p.title,
    c: p.context,
    u: p.url,
    i: p.icon,
    s: p.keywords,
  });
  const entries: Stored[] = input.pages.map((p) => page(p, "page"));
  for (const d of input.docs) {
    const h = d.headings
      .filter((x) => x.depth === 2 || x.depth === 3)
      .map((x): [string, string] => [x.text, x.slug]);
    entries.push({ ...page(d, "doc"), ...(h.length ? { h } : {}) });
  }
  for (const f of input.api) {
    entries.push({
      k: "api",
      t: f.name,
      c: `${f.operations.length} endpoints · ${f.blurb}`,
      u: `/docs/api/${f.slug}/`,
      o: f.operations.map((op) => [op.method, shortPath(op.path), sentence(op.summary), op.id]),
    });
  }
  // Drop what's said twice (a page also named by a card, say).
  const seen = new Set<string>();
  return entries.filter((e) => {
    const key = keyOf(e);
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}

/** The stored entries as a flat list, headings and endpoints after their page. */
export function expand(stored: Stored[]): Entry[] {
  return stored.flatMap(({ h, o, ...e }) => [
    e,
    ...(h ?? []).map(
      ([t, slug]): Entry => ({ k: "doc", t, c: e.t, u: `${e.u}#${slug}`, i: "Hash" }),
    ),
    ...(o ?? []).map(
      ([m, path, t, id]): Entry => ({ k: "api", t: t || id, c: path, m, u: `${e.u}#${id}`, s: id }),
    ),
  ]);
}

/** What identifies an entry, for recent picks. */
export const keyOf = (e: Entry) => `${e.u}|${e.t}`;

/** Lowercase without accents, one character for one, so positions match the original text. */
export const fold = (text: string) =>
  text
    .split("")
    .map((c) => (c.normalize("NFD")[0] ?? c).toLowerCase()[0] ?? c)
    .join("");
const words = (text: string) =>
  fold(text)
    .split(/[^a-z0-9]+/)
    .filter(Boolean);

/** `token`'s letters in order, close together, in `text`: a word typed with letters missing. */
function subsequence(token: string, text: string): boolean {
  let at = text.indexOf(token[0]!);
  if (at < 0) return false;
  const start = at;
  for (const c of token.slice(1)) {
    at = text.indexOf(c, at + 1);
    if (at < 0) return false;
  }
  return at - start < token.length + 2;
}

const BONUS: Record<Kind, number> = { page: 3, doc: 2, api: 0 };

/**
 * How well an entry matches, 0 for not at all. The whole query against the title first (equal,
 * then its start, then a word inside), then each word: every one must be found, in the title (a word
 * or its start), the context and extra words, or as letters in order in the title.
 */
export function score(e: Entry, query: string): number {
  const q = words(query);
  if (!q.length) return 0;
  const phrase = q.join(" ");
  const tw = words(e.t);
  const title = tw.join(" ");
  let best =
    title === phrase
      ? 100
      : title.startsWith(phrase)
        ? 80
        : ` ${title}`.includes(` ${phrase}`)
          ? 60
          : title.includes(phrase)
            ? 40
            : 0;
  for (const k of e.s?.split("|") ?? []) {
    const kw = words(k).join(" ");
    if (kw === phrase) best = Math.max(best, 70);
    else if (kw.startsWith(phrase)) best = Math.max(best, 50);
  }
  const extra = words(`${e.c ?? ""} ${e.s ?? ""} ${e.m ?? ""}`);
  let sum = 0;
  for (const token of q) {
    const s = tw.includes(token)
      ? 12
      : tw.some((w) => w.startsWith(token))
        ? 10
        : title.includes(token)
          ? 6
          : extra.some((w) => w.startsWith(token))
            ? 5
            : extra.some((w) => w.includes(token))
              ? 2
              : token.length >= 3 && subsequence(token, title)
                ? 1
                : 0;
    if (!s) return 0;
    sum += s;
  }
  // Shorter titles win a tie: they are closer to what was typed (an endpoint's sentence, less so).
  return best * 10 + sum * 2 + BONUS[e.k] - Math.min(title.length, 80) / 16;
}

/** Where the query's words are in `text`, as [start, end) ranges, merged. */
export function highlights(text: string, query: string): [number, number][] {
  const t = fold(text);
  const found: [number, number][] = [];
  for (const token of words(query)) {
    const at = t.search(new RegExp(`(^|[^a-z0-9])${token}`));
    const start = at < 0 ? t.indexOf(token) : at + (/[a-z0-9]/.test(t[at]!) ? 0 : 1);
    if (start >= 0) found.push([start, start + token.length]);
  }
  found.sort((a, b) => a[0] - b[0]);
  const merged: [number, number][] = [];
  for (const r of found) {
    const last = merged.at(-1);
    if (last && r[0] <= last[1]) last[1] = Math.max(last[1], r[1]);
    else merged.push(r);
  }
  return merged;
}

export type Group = { kind: Kind; label: string; entries: Entry[] };

/** The matches, best first, by kind: the kind with the best match leads, each kind capped. */
export function search(entries: Entry[], query: string): Group[] {
  const ranked = entries
    .map((e) => ({ e, s: score(e, query) }))
    .filter((r) => r.s > 0)
    .sort((a, b) => b.s - a.s);
  const groups: Group[] = [];
  for (const { e } of ranked) {
    let g = groups.find((x) => x.kind === e.k);
    if (!g) {
      g = { kind: e.k, label: KINDS.find((k) => k.kind === e.k)!.label, entries: [] };
      groups.push(g);
    }
    if (g.entries.length < KINDS.find((k) => k.kind === e.k)!.limit) g.entries.push(e);
  }
  return groups;
}
