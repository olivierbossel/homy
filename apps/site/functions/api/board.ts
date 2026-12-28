// The supporters of Element-3-Labs, who makes Homy and Lithium: Lithium's website already keeps the
// list (names only, never amounts), so this one asks it, at most once an hour in each data centre.
const SOURCE = "https://lithium.stream/api/board";

export const onRequestGet: PagesFunction = async ({ request, waitUntil }) => {
  const cache = caches.default;
  const key = new Request(new URL("/api/board", request.url).href);
  const hit = await cache.match(key);
  if (hit) return answer(await hit.text());
  try {
    const res = await fetch(SOURCE, { signal: AbortSignal.timeout(5000) });
    if (!res.ok) throw new Error(`${SOURCE} answered ${res.status}`);
    const board = (await res.json()) as { supporters?: unknown; private?: unknown };
    if (!Array.isArray(board.supporters) || typeof board.private !== "number")
      throw new Error(`${SOURCE} answered something else`);
    const body = JSON.stringify({ supporters: board.supporters, private: board.private });
    waitUntil(
      cache.put(key, new Response(body, { headers: { "cache-control": "public, max-age=3600" } })),
    );
    return answer(body);
  } catch (e) {
    console.error("board:", e instanceof Error ? e.message : e);
    return answer('{"error":"The supporters list isn’t available right now."}', 503);
  }
};

const answer = (body: string, status = 200) =>
  new Response(body, {
    status,
    headers: {
      "content-type": "application/json",
      "cache-control": status === 200 ? "public, max-age=300" : "no-store",
    },
  });
