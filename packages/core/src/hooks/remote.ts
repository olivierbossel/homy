import { type Schemas, unwrap } from "@homy/api-client";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { useApi, useHomy, useSession } from "../provider";
import type { SessionStore } from "../session";
import { keys } from "./keys";

/** Remote access settings, the tunnel's status and what the setup guides need (admins). */
export function useRemoteAccess(options: { poll?: boolean } = {}) {
  const api = useApi();
  return useQuery({
    queryKey: keys.instance("remote"),
    queryFn: async () => unwrap(await api.GET("/api/instance/remote")),
    // While the tunnel starts, its relay connects within seconds.
    refetchInterval: options.poll ? 3000 : false,
  });
}

export function useUpdateRemoteAccess() {
  const api = useApi();
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (body: Schemas["UpdateRemoteSettings"]) =>
      unwrap(await api.PATCH("/api/instance/remote", { body })),
    onSuccess: (data) => {
      qc.setQueryData(keys.instance("remote"), data);
      return qc.invalidateQueries({ queryKey: ["remote", "connect-info"] });
    },
  });
}

/** Try the public address from the server: DNS, HTTPS, and whether it reaches this Homy. */
export function useRemoteCheck() {
  const api = useApi();
  return useMutation({
    mutationFn: async () => unwrap(await api.POST("/api/instance/remote/check")),
  });
}

/** The public address and the tunnel's pairing code, for any signed-in member. */
export function useConnectInfo(enabled = true) {
  const api = useApi();
  return useQuery({
    queryKey: ["remote", "connect-info"],
    enabled,
    queryFn: async () => unwrap(await api.GET("/api/remote/connect-info")),
  });
}

/** How an app opens the server's tunnel: a loopback address that forwards to it. */
export interface RemoteAdapter {
  /** Opens the tunnel for a pairing code and returns its `http://127.0.0.1:<port>` address. */
  open(ticket: string): Promise<string>;
  close(): Promise<void>;
}

/** Whether `input` is a pairing code rather than an address. */
export function isPairingCode(input: string): boolean {
  return /^homy[a-z2-7]{40,}$/i.test(input.replace(/\s+/g, ""));
}

/** Whether a Homy answers at `url` within `timeoutMs`. */
export async function probeServer(url: string, timeoutMs = 2500): Promise<boolean> {
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), timeoutMs);
  try {
    const r = await fetch(`${url.replace(/\/$/, "")}/api/health`, { signal: ctrl.signal });
    return r.ok;
  } catch {
    return false;
  } finally {
    clearTimeout(timer);
  }
}

/**
 * Pick the way to the server: its address when it answers (at home, or a public domain), else
 * its tunnel when the app was paired. Call again when the network changes.
 */
export async function connectRemote(session: SessionStore, adapter: RemoteAdapter | undefined) {
  const { serverUrl, remoteTicket, tunnelUrl } = session.getState();
  if (!adapter || !remoteTicket) return;
  if (serverUrl && (await probeServer(serverUrl))) {
    if (tunnelUrl) {
      session.getState().setTunnelUrl(null);
      await adapter.close().catch(() => {});
    }
    return;
  }
  if (tunnelUrl && (await probeServer(tunnelUrl, 5000))) return;
  try {
    session.getState().setTunnelUrl(await adapter.open(remoteTicket));
  } catch {
    session.getState().setTunnelUrl(null);
  }
}

/**
 * Keep the pairing code of the server the member is signed in to, so the app still reaches it
 * away from home. Only apps that can open a tunnel need it.
 */
export function useRememberRemote(canTunnel: boolean) {
  const { session } = useHomy();
  const token = useSession((s) => s.token);
  const info = useConnectInfo(canTunnel && !!token);
  const ticket = info.data?.ticket;
  useEffect(() => {
    if (info.isSuccess && ticket !== undefined && session.getState().remoteTicket !== ticket) {
      session.getState().setRemoteTicket(ticket ?? null);
    }
  }, [info.isSuccess, ticket, session]);
}

/** The host of an address (`homy.example.org`). */
export function hostOf(url: string): string {
  try {
    // Relay addresses are fully qualified (`relay.example.org.`).
    return new URL(url).host.replace(/\.$/, "");
  } catch {
    return url;
  }
}

/** An nginx site forwarding a domain to Homy, with HTTPS from certbot. */
export function nginxConfig(opts: {
  publicUrl: string;
  upstream: string;
  maxRequestBytes: number;
}): string {
  const host = new URL(opts.publicUrl).hostname;
  const mb = Math.ceil(opts.maxRequestBytes / (1024 * 1024));
  return `server {
    listen 80;
    server_name ${host};
    return 301 https://$host$request_uri;
}

server {
    listen 443 ssl;
    http2 on;
    server_name ${host};

    ssl_certificate     /etc/letsencrypt/live/${host}/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/${host}/privkey.pem;

    # Videos and imports are large: let them through, and stream them.
    client_max_body_size ${mb}m;
    proxy_request_buffering off;
    proxy_buffering off;
    proxy_read_timeout 1h;
    proxy_send_timeout 1h;

    location / {
        proxy_pass http://${opts.upstream};
        proxy_http_version 1.1;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection "upgrade";
    }
}`;
}

/** A Caddyfile site forwarding a domain to Homy; Caddy gets the certificate itself. */
export function caddyConfig(opts: { publicUrl: string; upstream: string }): string {
  return `${new URL(opts.publicUrl).hostname} {
\tencode zstd gzip
\treverse_proxy ${opts.upstream}
}`;
}
