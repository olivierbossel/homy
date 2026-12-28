// The repository's guides (`docs/*.md`) as the site's pages: cut by heading, with links that lead
// to the page where each heading ended up. Pure functions, so tests can feed them small guides.
import type { DocPage, Source } from "../data/docs.ts";
import { REPO } from "../data/site.ts";

export interface Section {
  title: string;
  body: string;
}
export interface Guide {
  /** The text before the first `##`, without the file's `#` title. */
  intro: string;
  sections: Section[];
}

/** The lines of a Markdown text, with whether each is inside a code fence. */
function* lines(text: string): Generator<[string, boolean]> {
  let fence = "";
  for (const line of text.split("\n")) {
    const mark = line.match(/^\s*(```+|~~~+)/)?.[1] ?? "";
    const inside = fence !== "";
    if (!fence) fence = mark;
    else if (mark.startsWith(fence)) fence = "";
    yield [line, inside || mark !== ""];
  }
}

export function split(text: string): Guide {
  const guide: Guide = { intro: "", sections: [] };
  for (const [line, code] of lines(text)) {
    const current = guide.sections.at(-1);
    if (!code && /^# /.test(line)) continue;
    if (!code && line.startsWith("## "))
      guide.sections.push({ title: line.slice(3).trim(), body: "" });
    else if (current) current.body += `${line}\n`;
    else guide.intro += `${line}\n`;
  }
  return guide;
}

/** GitHub's anchor for a heading (Astro's too). */
export const slug = (heading: string) =>
  heading
    .toLowerCase()
    .replace(/`|\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .trim()
    .replace(/\s/g, "-");

const headings = (text: string) => {
  const found: string[] = [];
  for (const [line, code] of lines(text)) {
    const h = !code && line.match(/^#{2,6}\s+(.*)$/);
    if (h) found.push(slug(h[1]!));
  }
  return found;
};

const url = (id: string) => `/docs/${id}/`;

/** The text one source gives a page. A page made of one section takes its name as the page's title. */
function pick(guide: Guide, source: Source, alone: boolean): string {
  const chosen = source.sections
    ? source.sections.map((title) => {
        const found = guide.sections.find((s) => s.title === title);
        if (!found)
          throw new Error(`${source.file} has no "## ${title}" (apps/site/src/data/docs.ts)`);
        return found;
      })
    : guide.sections;
  const intro = source.intro || !source.sections ? guide.intro : "";
  if (alone && !intro && chosen.length === 1) return raise(chosen[0]!.body);
  return `${intro}\n${chosen.map((s) => `## ${s.title}\n${s.body}`).join("\n")}`;
}

/** The headings of a section shown on its own go up a level. */
const raise = (body: string) =>
  [...lines(body)].map(([l, code]) => (code ? l : l.replace(/^##(#+ )/, "#$1"))).join("\n");

/** Each page's Markdown, by id. `read` gives a file of the repository. */
export function build(pages: DocPage[], read: (file: string) => string): Map<string, string> {
  const files = new Map<string, Guide>();
  for (const { file } of pages.flatMap((p) => p.sources))
    if (!files.has(file)) files.set(file, split(read(file)));

  // Where each heading of each file is on the site.
  const where = new Map<string, string>();
  for (const page of pages)
    for (const source of page.sources) {
      const guide = files.get(source.file)!;
      if (!where.has(source.file)) where.set(source.file, url(page.id));
      const alone = page.sources.length === 1 && !source.intro && source.sections?.length === 1;
      for (const s of guide.sections) {
        if (source.sections && !source.sections.includes(s.title)) continue;
        const key = `${source.file}#${slug(s.title)}`;
        if (where.has(key)) throw new Error(`"${s.title}" of ${source.file} is on two pages`);
        where.set(key, alone ? url(page.id) : `${url(page.id)}#${slug(s.title)}`);
        for (const h of headings(s.body)) {
          const sub = `${source.file}#${h}`;
          if (!where.has(sub)) where.set(sub, `${url(page.id)}#${h}`);
        }
      }
    }
  for (const [file, guide] of files)
    for (const s of guide.sections)
      if (!where.has(`${file}#${slug(s.title)}`))
        throw new Error(
          `"## ${s.title}" of ${file} has no page on the website: add it to one in apps/site/src/data/docs.ts`,
        );

  const link = (from: string, target: string) => {
    if (/^([a-z]+:|\/)/.test(target)) return target;
    const [path = "", anchor] = target.split("#");
    const file = path ? new URL(path, `file:///${from}`).pathname.slice(1) : from;
    const key = anchor ? `${file}#${anchor}` : file;
    const found = where.get(key);
    if (found) return found;
    if (files.has(file)) throw new Error(`${from} links to ${target}, which doesn't exist`);
    return `${REPO}/blob/main/${file}${anchor ? `#${anchor}` : ""}`;
  };
  const relink = (from: string, text: string) =>
    [...lines(text)]
      .map(([line, code]) =>
        code
          ? line
          : line
              .replace(/\]\(([^)\s]+)\)/g, (_, t: string) => `](${link(from, t)})`)
              // `http://<your-server>` outside code would be taken for an HTML tag.
              .replace(/(https?:\/\/)<([^>]+)>(?=[^`]*(?:`[^`]*`[^`]*)*$)/g, "$1&lt;$2&gt;"),
      )
      .join("\n");

  return new Map(
    pages.map((page) => [
      page.id,
      page.sources
        .map((s) => relink(s.file, pick(files.get(s.file)!, s, page.sources.length === 1)))
        .join("\n\n"),
    ]),
  );
}
