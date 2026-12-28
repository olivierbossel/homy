import { describe, expect, it, vi } from "vitest";
import {
  buildServerLink,
  checkUrls,
  isHomeHost,
  type ProbeAnswer,
  parseServerLink,
  readHealth,
  readServerInput,
  serverUrls,
} from "./setup";

const code = `homy${"a2".repeat(30)}`;
const health = {
  app: "homy",
  status: "ok",
  version: "0.1.0",
  database: "ok",
  signup: "open",
  first_run: false,
};
const answer = (body: unknown, status = 200): ProbeAnswer => ({ kind: "answer", status, body });

describe("links", () => {
  it("reads back what it writes", () => {
    const link = { server: "http://192.168.1.5:8787", code, invite: "AB12-cd34" };
    expect(parseServerLink(buildServerLink(link))).toEqual(link);
  });

  it("keeps only what leads to a server", () => {
    expect(parseServerLink(`homy://connect?code=${code}&token=secret&session=x`)).toEqual({ code });
    expect(parseServerLink("homy://connect?invite=AB12cd34")).toBeNull();
    expect(parseServerLink("homy://connect?server=homy.example.org&invite=<script>")).toEqual({
      server: "homy.example.org",
    });
  });

  it("refuses links made to mislead", () => {
    for (const bad of [
      "homy://connect?server=javascript:alert(1)",
      "homy://connect?server=javascript://x/%0aalert(1)",
      "homy://connect?server=file:///etc/passwd",
      "homy://connect?server=https://homy.example.org@evil.example",
      "homy://connect?server=homy.example.org%20evil.example",
      "homy://settings?server=homy.example.org",
      "https://evil.example/connect?server=homy.example.org",
      "",
    ])
      expect(parseServerLink(bad), bad).toBeNull();
  });
});

describe("what a member types", () => {
  it("tells codes, links and addresses apart", () => {
    expect(readServerInput(` ${code.slice(0, 20)}\n${code.slice(20)} `)).toEqual({ code });
    expect(readServerInput("homy.example.org")).toEqual({ server: "homy.example.org" });
    expect(readServerInput(`homy://connect?code=${code}`)).toEqual({ code });
    expect(readServerInput("my server")).toBeNull();
  });

  it("tries http at home and https elsewhere", () => {
    expect(serverUrls("192.168.1.5")).toEqual([
      "http://192.168.1.5:8787",
      "http://192.168.1.5",
      "https://192.168.1.5",
    ]);
    expect(serverUrls("nas:9000/")).toEqual(["http://nas:9000", "https://nas:9000"]);
    expect(serverUrls("homy.example.org")).toEqual(["https://homy.example.org"]);
    expect(serverUrls("https://example.org/homy/")).toEqual(["https://example.org/homy"]);
  });

  it("knows the home network", () => {
    for (const h of [
      "localhost",
      "10.0.0.4",
      "172.20.1.1",
      "nas.local",
      "mini",
      "[::1]",
      "[fd12::1]",
      "100.101.1.1",
    ])
      expect(isHomeHost(h), h).toBe(true);
    for (const h of [
      "172.32.0.1",
      "8.8.8.8",
      "homy.example.org",
      "local.example.org",
      "[2001:db8::1]",
      "100.1.1.1",
    ])
      expect(isHomeHost(h), h).toBe(false);
  });
});

describe("checking a server", () => {
  it("names what is wrong", () => {
    expect(readHealth(answer(health))).toEqual({ health });
    expect(readHealth(answer({ ...health, app: undefined }))).toEqual({ problem: "too_old" });
    expect(readHealth(answer("<html>"))).toEqual({ problem: "not_homy" });
    expect(readHealth(answer(null, 404))).toEqual({ problem: "not_homy" });
    expect(readHealth({ kind: "certificate" })).toEqual({ problem: "certificate" });
  });

  it("keeps the first address that is Homy", async () => {
    const probe = vi.fn(async (url: string) =>
      url.includes(":8787") ? answer("router") : answer(health),
    );
    const r = await checkUrls(serverUrls("192.168.1.5"), probe);
    expect(r).toEqual({ ok: { url: "http://192.168.1.5", tunnel: false, health } });
    expect(probe).toHaveBeenCalledTimes(2);
  });

  it("says the most telling problem", async () => {
    const probe = async (url: string): Promise<ProbeAnswer> =>
      url.startsWith("https") ? { kind: "certificate" } : { kind: "unreachable" };
    expect(await checkUrls(serverUrls("nas:9000"), probe)).toEqual({ problem: "certificate" });
  });

  it("never asks a server on the internet without https", async () => {
    const probe = vi.fn();
    expect(await checkUrls(["http://homy.example.org"], probe)).toEqual({ problem: "insecure" });
    expect(probe).not.toHaveBeenCalled();
  });
});
