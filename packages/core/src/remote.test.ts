import { afterEach, describe, expect, it, vi } from "vitest";
import {
  caddyConfig,
  connectRemote,
  hostOf,
  isPairingCode,
  nginxConfig,
  type RemoteAdapter,
} from "./hooks/remote";
import { baseUrl, createSessionStore } from "./session";
import { memoryStorage } from "./storage";

const code = `homy${"a".repeat(60)}`;

function adapter(url = "http://127.0.0.1:5555") {
  return {
    open: vi.fn<RemoteAdapter["open"]>(async () => url),
    close: vi.fn<RemoteAdapter["close"]>(async () => {}),
  };
}

/** `fetch` answering /api/health for the given bases only. */
function serversUp(...up: string[]) {
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: string) => {
      if (up.some((u) => input === `${u}/api/health`)) return new Response("{}", { status: 200 });
      throw new TypeError("network error");
    }),
  );
}

afterEach(() => vi.unstubAllGlobals());

describe("remote access", () => {
  it("tells pairing codes from addresses", () => {
    expect(isPairingCode(code)).toBe(true);
    expect(isPairingCode(`  ${code.slice(0, 30)}\n${code.slice(30)} `)).toBe(true);
    expect(isPairingCode("homy.example.org")).toBe(false);
    expect(isPairingCode("https://homy.example.org")).toBe(false);
    expect(isPairingCode("homy")).toBe(false);
  });

  it("names hosts without the trailing dot of a fully qualified name", () => {
    expect(hostOf("https://use1-1.relay.n0.iroh.link./")).toBe("use1-1.relay.n0.iroh.link");
    expect(hostOf("https://homy.example.org:8443")).toBe("homy.example.org:8443");
  });

  it("writes an nginx site for the domain", () => {
    const conf = nginxConfig({
      publicUrl: "https://homy.example.org",
      upstream: "192.168.1.20:8787",
      maxRequestBytes: 1024 * 1024 * 1024,
    });
    expect(conf).toContain("server_name homy.example.org;");
    expect(conf).toContain("proxy_pass http://192.168.1.20:8787;");
    expect(conf).toContain("client_max_body_size 1024m;");
    expect(conf).toContain("/etc/letsencrypt/live/homy.example.org/fullchain.pem");
    expect(caddyConfig({ publicUrl: "https://homy.example.org", upstream: "homy:8787" })).toBe(
      "homy.example.org {\n\tencode zstd gzip\n\treverse_proxy homy:8787\n}",
    );
  });

  it("uses the server's address when it answers, else the tunnel", async () => {
    const session = createSessionStore(memoryStorage());
    session.getState().setServerUrl("http://192.168.1.20:8787");
    session.getState().setRemoteTicket(code);
    const remote = adapter();

    // At home: the address answers, no tunnel.
    serversUp("http://192.168.1.20:8787");
    await connectRemote(session, remote);
    expect(remote.open).not.toHaveBeenCalled();
    expect(baseUrl(session.getState())).toBe("http://192.168.1.20:8787");

    // Away: the tunnel opens and requests go through it.
    serversUp("http://127.0.0.1:5555");
    await connectRemote(session, remote);
    expect(remote.open).toHaveBeenCalledWith(code);
    expect(baseUrl(session.getState())).toBe("http://127.0.0.1:5555");

    // Back home: the tunnel closes.
    serversUp("http://192.168.1.20:8787");
    await connectRemote(session, remote);
    expect(remote.close).toHaveBeenCalled();
    expect(baseUrl(session.getState())).toBe("http://192.168.1.20:8787");
  });

  it("does nothing without a pairing code or an adapter", async () => {
    const session = createSessionStore(memoryStorage());
    session.getState().setServerUrl("http://192.168.1.20:8787");
    const remote = adapter();
    serversUp();
    await connectRemote(session, remote);
    await connectRemote(session, undefined);
    expect(remote.open).not.toHaveBeenCalled();
    expect(session.getState().tunnelUrl).toBeNull();
  });

  it("keeps the pairing code, not the tunnel address", async () => {
    const storage = memoryStorage();
    const a = createSessionStore(storage);
    a.getState().setRemoteTicket(code);
    a.getState().setTunnelUrl("http://127.0.0.1:5555");
    const b = createSessionStore(storage);
    await b.getState().hydrate();
    expect(b.getState().remoteTicket).toBe(code);
    expect(b.getState().tunnelUrl).toBeNull();
  });
});
