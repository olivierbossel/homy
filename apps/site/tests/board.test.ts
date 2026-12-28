import { afterEach, expect, it, vi } from "vitest";
import { onRequestGet } from "../functions/api/board";

afterEach(() => vi.unstubAllGlobals());

/** The answer of `/api/board` while Lithium's website answers `source`. */
async function ask(source: () => Response, kept = new Map<string, Response>()) {
  const fetched = vi.fn(async () => source());
  vi.stubGlobal("fetch", fetched);
  vi.stubGlobal("caches", {
    default: {
      match: async (k: Request) => kept.get(k.url)?.clone(),
      put: async (k: Request, r: Response) => void kept.set(k.url, r),
    },
  });
  const context = { request: new Request("https://homy.space/api/board"), waitUntil: () => {} };
  const res = await onRequestGet(context as unknown as Parameters<typeof onRequestGet>[0]);
  return { res, fetched, kept };
}

it("gives the supporters, and asks for them once an hour", async () => {
  const board = { supporters: [{ name: "Ana", avatar: "", url: "" }], private: 1 };
  const first = await ask(() => Response.json({ ...board, other: "left out" }));
  expect(await first.res.json()).toEqual(board);
  const second = await ask(() => Response.json({}), first.kept);
  expect(await second.res.json()).toEqual(board);
  expect(second.fetched).not.toHaveBeenCalled();
});

it("says so when the list can't be had, and doesn't keep that answer", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  for (const bad of [() => new Response("no", { status: 500 }), () => Response.json({ a: 1 })]) {
    const { res, kept } = await ask(bad);
    expect(res.status).toBe(503);
    expect(res.headers.get("cache-control")).toBe("no-store");
    expect(kept.size).toBe(0);
  }
});
