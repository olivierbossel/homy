import { expect, it, vi } from "vitest";
import { onRequest } from "../functions/_middleware";

async function open(login?: string, sent?: string) {
  const next = vi.fn(async () => new Response("the page"));
  const request = new Request("https://homy.space/", {
    headers: sent ? { authorization: `Basic ${btoa(sent)}` } : {},
  });
  const context = { request, env: { SITE_LOGIN: login }, next };
  const res = await onRequest(context as unknown as Parameters<typeof onRequest>[0]);
  return { res, next };
}

it("asks for the login while there is one", async () => {
  for (const sent of [undefined, "ana:wrong", "ana"]) {
    const { res, next } = await open("ana:secret", sent);
    expect(res.status).toBe(401);
    expect(res.headers.get("www-authenticate")).toContain("Basic");
    expect(next).not.toHaveBeenCalled();
  }
});

it("opens with the login, and still tells search engines to stay out", async () => {
  const { res } = await open("ana:secret", "ana:secret");
  expect(await res.text()).toBe("the page");
  expect(res.headers.get("x-robots-tag")).toContain("noindex");
});

it("is open to everyone without a login", async () => {
  const { res } = await open();
  expect(res.status).toBe(200);
  expect(res.headers.has("x-robots-tag")).toBe(false);
});
