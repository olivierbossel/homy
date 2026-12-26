// The markup of chat messages, as a tree to draw: never as HTML.
import type { ChatMessage } from "./api";

export type Mark = "bold" | "italic" | "strike" | "code";
export type Piece = { text: string; marks: Mark[]; href?: string };

const TAGS: Record<string, Mark> = {
  b: "bold",
  strong: "bold",
  i: "italic",
  em: "italic",
  s: "strike",
  code: "code",
  pre: "code",
};
const ENTITIES: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"' };
const decode = (s: string) => s.replace(/&(amp|lt|gt|quot);/g, (_, e: string) => ENTITIES[e] ?? "");

/** Telegram's HTML subset. Tags it doesn't know are shown as text. */
function telegram(html: string): Piece[] {
  const out: Piece[] = [];
  const open: string[] = [];
  let href: string | undefined;
  const push = (raw: string) => {
    if (raw)
      out.push({
        text: decode(raw),
        marks: open.flatMap((t) => TAGS[t] ?? []),
        ...(href ? { href } : {}),
      });
  };
  let last = 0;
  for (const m of html.matchAll(/<(\/?)(\w+)(?:\s+href="([^"]*)")?>/g)) {
    const [all, close, name = "", link] = m;
    const tag = name.toLowerCase();
    if (!(tag in TAGS) && tag !== "a") continue;
    push(html.slice(last, m.index));
    last = m.index + all.length;
    if (tag === "a") href = !close && /^https?:/i.test(link ?? "") ? decode(link ?? "") : undefined;
    else if (close) open.splice(open.lastIndexOf(tag), open.includes(tag) ? 1 : 0);
    else open.push(tag);
  }
  push(html.slice(last));
  return out;
}

/** WhatsApp's `*bold*`, `_italic_`, `~strike~` and `` `code` ``. */
function whatsapp(text: string): Piece[] {
  const out: Piece[] = [];
  const kinds: Record<string, Mark> = { "*": "bold", _: "italic", "~": "strike", "`": "code" };
  let last = 0;
  for (const m of text.matchAll(/(?<![\w*_~`])([*_~`])(\S(?:[^\n]*?\S)?)\1(?![\w*_~`])/g)) {
    if (m.index > last) out.push({ text: text.slice(last, m.index), marks: [] });
    out.push({ text: m[2] ?? "", marks: [kinds[m[1] ?? ""] ?? "bold"] });
    last = m.index + m[0].length;
  }
  if (last < text.length) out.push({ text: text.slice(last), marks: [] });
  return out;
}

export function pieces(m: Pick<ChatMessage, "text" | "format">): Piece[] {
  if (m.format === "html") return telegram(m.text);
  if (m.format === "whatsapp") return whatsapp(m.text);
  return m.text ? [{ text: m.text, marks: [] }] : [];
}

export const plain = (m: Pick<ChatMessage, "text" | "format">) =>
  pieces(m)
    .map((p) => p.text)
    .join("");
