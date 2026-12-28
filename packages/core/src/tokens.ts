/** Tokens a member writes in a text, such as `{year}` in `Bills/{year}`. */

/** A token a field accepts: its name (`year`, written `{year}`) and what it stands for. */
export type Token = { name: string; label: string };

/** Where the token being written stands in the text, and what is written of it so far. */
export type TokenRange = { start: number; end: number; query: string };

/**
 * The token being written at the caret: `{ye|` or `{ye|ar}`. `null` outside of one: no `{` in
 * this part of the path, or a `}` already closed it.
 */
export function tokenAt(text: string, caret: number): TokenRange | null {
  const query = /\{([^{}/]*)$/.exec(text.slice(0, caret))?.[1];
  if (query === undefined) return null;
  // Take in the rest of the token only when it is closed, never the text that follows it.
  const rest = /^[\p{L}_]*\}/u.exec(text.slice(caret))?.[0] ?? "";
  return { start: caret - query.length - 1, end: caret + rest.length, query };
}

/** The words of a text, each after a space, without case or accents. */
export const searchWords = (s: string) =>
  ` ${s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase()}`.replace(/[^\p{L}\p{N}]+/gu, " ");

/** The tokens with the query at the start of a word of their name or label, whatever its case and accents. */
export function filterTokens(tokens: readonly Token[], query: string): Token[] {
  const q = searchWords(query).trimEnd();
  return tokens.filter((x) => searchWords(x.name).includes(q) || searchWords(x.label).includes(q));
}

/** Write a token over the range; the caret goes right after it. */
export function insertToken(
  text: string,
  range: Pick<TokenRange, "start" | "end">,
  name: string,
): { text: string; caret: number } {
  const token = `{${name}}`;
  return {
    text: text.slice(0, range.start) + token + text.slice(range.end),
    caret: range.start + token.length,
  };
}
