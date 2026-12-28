import type { Schemas } from "@homy/api-client";
import { isPairingCode } from "./hooks/remote";

/** The port of a server whose owner chose none. */
export const DEFAULT_PORT = 8787;

/** What leads to a server: from a link, a QR code, or what the member typed. */
export interface ServerLink {
  /** Its address, with a scheme or without. */
  server?: string;
  /** The pairing code of its tunnel. */
  code?: string;
  /** An invitation to a household on it. */
  invite?: string;
}

/** A server found on the home network. */
export interface FoundServer {
  id: string;
  name: string;
  version: string;
  /** Where it answers, best first. */
  urls: string[];
}

export type SetupProblem =
  /** Nothing answers there. */
  | "unreachable"
  /** Something answers that isn't Homy. */
  | "not_homy"
  /** Its certificate isn't valid. */
  | "certificate"
  /** The system keeps the app off the home network until the member allows it. */
  | "network_off"
  /** Plain http outside the home. */
  | "insecure"
  /** Homy, but older than this app can use. */
  | "too_old"
  /** The pairing code leads nowhere: tunnel off, or a server that is off. */
  | "tunnel"
  /** A pairing code in a browser, which can't open tunnels. */
  | "apps_only"
  /** What was typed is no address, code or link. */
  | "invalid";

/** What came back from asking an address for its health. */
export type ProbeAnswer =
  | { kind: "answer"; status: number; body: unknown }
  | { kind: "unreachable" }
  | { kind: "certificate" }
  | { kind: "network_off" };

/** What the installed apps can do that a browser can't. */
export interface SetupAdapter {
  /** The Homy servers of the home network, found within a few seconds; null when the app may not look. */
  find?(): Promise<FoundServer[] | null>;
  /** Scans a QR code; null when the member closed the camera. */
  scan?(): Promise<string | null>;
  /** Asks `url` for `/api/health`, and says why when it can't. */
  probe?(url: string): Promise<ProbeAnswer>;
  /** Calls back with each `homy://` link the app is opened with. Returns a cleanup. */
  onLink?(open: (link: string) => void): () => void;
}

/** A server that was checked, ready to confirm. */
export interface CheckedServer {
  url: string;
  /** Reached through its tunnel. */
  tunnel: boolean;
  /** What it calls itself on the home network (the computer's name when its owner chose none). */
  name?: string;
  health: Schemas["Health"];
}

export type CheckResult = { ok: CheckedServer } | { problem: SetupProblem };

const INVITE = /^[\w-]{4,64}$/;

/** A `homy://connect` link. Everything else it might hold is ignored; unusable parts too. */
export function parseServerLink(input: string): ServerLink | null {
  let url: URL;
  try {
    url = new URL(input.trim());
  } catch {
    return null;
  }
  // `homy://connect?…`: some platforms read `connect` as the host, others as the path.
  if (url.protocol !== "homy:") return null;
  if ((url.host || url.pathname.replace(/^\/+/, "")).replace(/\/+$/, "") !== "connect") return null;
  const server = url.searchParams.get("server") ?? "";
  const code = (url.searchParams.get("code") ?? "").replace(/\s+/g, "");
  const invite = url.searchParams.get("invite") ?? "";
  const link: ServerLink = {};
  if (serverUrls(server).length) link.server = server.trim();
  if (isPairingCode(code)) link.code = code;
  if (INVITE.test(invite)) link.invite = invite;
  return link.server || link.code ? link : null;
}

export function buildServerLink(link: ServerLink): string {
  const q = new URLSearchParams();
  if (link.server) q.set("server", link.server);
  if (link.code) q.set("code", link.code);
  if (link.invite) q.set("invite", link.invite);
  return `homy://connect?${q}`;
}

/** What a member typed, pasted or scanned: a link, a pairing code or an address. */
export function readServerInput(input: string): ServerLink | null {
  const text = input.trim();
  if (/^homy:/i.test(text)) return parseServerLink(text);
  if (isPairingCode(text)) return { code: text.replace(/\s+/g, "") };
  return serverUrls(text).length ? { server: text } : null;
}

/** Whether a host is on the home network, or this computer: plain http stays inside. */
export function isHomeHost(host: string): boolean {
  const h = host
    .toLowerCase()
    .replace(/^\[|\]$/g, "")
    .replace(/\.$/, "");
  if (h.includes(":"))
    return h === "::1" || /^f[cd][0-9a-f]{2}:/.test(h) || /^fe[89ab][0-9a-f]:/.test(h);
  const ip = h.match(/^(\d{1,3})\.(\d{1,3})\.\d{1,3}\.\d{1,3}$/);
  if (ip) {
    const [a, b] = [Number(ip[1]), Number(ip[2])];
    return (
      a === 10 ||
      a === 127 ||
      (a === 172 && b >= 16 && b <= 31) ||
      (a === 192 && b === 168) ||
      (a === 169 && b === 254) ||
      // Private networks such as Tailscale's, encrypted by themselves.
      (a === 100 && b >= 64 && b <= 127)
    );
  }
  return !h.includes(".") || /\.(local|lan|home|internal|home\.arpa|fritz\.box|localhost)$/.test(h);
}

/** The addresses to try for what was typed, best first; none when it is no address. */
export function serverUrls(input: string): string[] {
  const text = input.trim().replace(/\/+$/, "");
  if (!text || /\s/.test(text)) return [];
  const scheme = text.match(/^([a-z][a-z0-9+.-]*):\/\//i)?.[1]?.toLowerCase();
  if (scheme && scheme !== "http" && scheme !== "https") return [];
  let url: URL;
  try {
    url = new URL(scheme ? text : `http://${text}`);
  } catch {
    return [];
  }
  // `https://homy.example.org@evil.example`: an address that says one thing and goes elsewhere.
  if (!url.hostname || url.username || url.password) return [];
  const path = url.pathname.replace(/\/+$/, "");
  const at = (s: string, host: string) => `${s}://${host}${path}`;
  if (scheme) return [at(scheme, url.host)];
  if (!isHomeHost(url.hostname)) return [at("https", url.host)];
  // `new URL` drops :80, which was asked for.
  const port = /:\d+$/.test(text.split("/")[0] ?? "");
  return port
    ? [at("http", url.host), at("https", url.host)]
    : [at("http", `${url.hostname}:${DEFAULT_PORT}`), at("http", url.host), at("https", url.host)];
}

/** What an answer of `/api/health` says about the server. */
export function readHealth(
  answer: ProbeAnswer,
): { health: Schemas["Health"] } | { problem: SetupProblem } {
  if (answer.kind !== "answer") return { problem: answer.kind };
  const body = answer.body as Partial<Schemas["Health"]> | null;
  if (answer.status !== 200 || typeof body !== "object" || body === null)
    return { problem: "not_homy" };
  if (body.app === "homy") return { health: body as Schemas["Health"] };
  // Homy before it said its name: it lacks what this app needs.
  if (typeof body.version === "string" && "first_run" in body) return { problem: "too_old" };
  return { problem: "not_homy" };
}

/** The check of a browser, which can't tell why an address doesn't answer. */
export async function fetchProbe(url: string, timeoutMs = 6000): Promise<ProbeAnswer> {
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), timeoutMs);
  try {
    const r = await fetch(`${url}/api/health`, { signal: ctrl.signal, credentials: "omit" });
    const body = await r.json().catch(() => null);
    return { kind: "answer", status: r.status, body };
  } catch {
    return { kind: "unreachable" };
  } finally {
    clearTimeout(timer);
  }
}

/** The more a problem says about the server, the later it is here. */
const TELLING: SetupProblem[] = [
  "invalid",
  "unreachable",
  "network_off",
  "not_homy",
  "certificate",
  "insecure",
  "too_old",
];

/** Checks the addresses one after the other, and keeps the first that is a Homy server. */
export async function checkUrls(
  urls: string[],
  probe: (url: string) => Promise<ProbeAnswer> = fetchProbe,
): Promise<CheckResult> {
  let problem: SetupProblem = urls.length ? "unreachable" : "invalid";
  for (const url of urls) {
    const { protocol, hostname } = new URL(url);
    const found =
      protocol === "http:" && !isHomeHost(hostname)
        ? { problem: "insecure" as const }
        : readHealth(await probe(url));
    if ("health" in found) return { ok: { url, tunnel: false, health: found.health } };
    if (TELLING.indexOf(found.problem) > TELLING.indexOf(problem)) problem = found.problem;
  }
  return { problem };
}

/** What people call a checked server: its name, else its host. */
export function serverName(s: CheckedServer): string | null {
  return s.health.name ?? s.name ?? (s.tunnel ? null : new URL(s.url).hostname);
}
