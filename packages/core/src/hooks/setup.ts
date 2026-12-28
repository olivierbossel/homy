import { useQuery } from "@tanstack/react-query";
import { useCallback, useRef, useState } from "react";
import { useHomy, useSession } from "../provider";
import {
  buildServerLink,
  type CheckedServer,
  type CheckResult,
  checkUrls,
  fetchProbe,
  isHomeHost,
  type ProbeAnswer,
  readHealth,
  readServerInput,
  type ServerLink,
  type SetupProblem,
  serverUrls,
} from "../setup";
import { connectRemote, useConnectInfo } from "./remote";

/** The Homy servers of the home network, looked for again while the list shows. */
export function useFoundServers(enabled: boolean) {
  const { setup } = useHomy();
  const find = setup?.find;
  return useQuery({
    queryKey: ["setup", "found"],
    enabled: enabled && !!find,
    retry: false,
    // A server that stops leaves the list at the next look.
    refetchInterval: 4000,
    gcTime: 0,
    queryFn: async () => (find ? await find() : []),
  });
}

interface Candidate {
  urls: string[];
  name?: string;
  code?: string;
  invite?: string;
}

/** Checks the server a member chose, and goes to it once they confirm. */
export function useServerSetup() {
  const { session, queryClient, remote, setup, api } = useHomy();
  const [checking, setChecking] = useState(false);
  const [problem, setProblem] = useState<SetupProblem | null>(null);
  const [checked, setChecked] = useState<(CheckedServer & Candidate) | null>(null);
  // The last check wins: an answer that comes after the member chose another server is dropped.
  const turn = useRef(0);

  const reset = useCallback(() => {
    turn.current++;
    setChecking(false);
    setProblem(null);
    setChecked(null);
    // Looking through another server's tunnel closed the one in use.
    void connectRemote(session, remote);
  }, [session, remote]);

  const check = useCallback(
    async (to: Candidate): Promise<CheckedServer | null> => {
      const mine = ++turn.current;
      setChecking(true);
      setProblem(null);
      setChecked(null);
      const probe = setup?.probe ?? fetchProbe;
      let result: CheckResult = { problem: "invalid" };
      if (to.urls.length) result = await checkUrls(to.urls, probe);
      if ("problem" in result && to.code) {
        result = remote ? await throughTunnel(to.code, remote.open) : { problem: "apps_only" };
      }
      if (mine !== turn.current) return null;
      setChecking(false);
      if ("problem" in result) {
        setProblem(result.problem);
        return null;
      }
      setChecked({ ...to, ...result.ok });
      return result.ok;
    },
    [remote, setup],
  );

  /** Checks what was typed, pasted or scanned. */
  const checkInput = useCallback(
    async (input: string) => {
      const link = readServerInput(input);
      if (!link) {
        setChecked(null);
        setProblem("invalid");
        return null;
      }
      return check(candidate(link));
    },
    [check],
  );

  /** Goes to the checked server; returns the page that comes next. */
  const confirm = useCallback(
    async (server: CheckedServer & Candidate): Promise<"/" | "/login" | "/register"> => {
      const s = session.getState();
      const same = server.tunnel
        ? s.remoteTicket === server.code
        : s.serverUrl === server.url && !s.tunnelUrl;
      if (s.token && same) return "/";
      if (s.token) {
        await api.POST("/api/auth/logout").catch(() => {});
        s.signOut();
      }
      queryClient.clear();
      s.setServer({
        // The way that was checked, only: a link could name one server and pair with another. Once
        // signed in, the server gives its own pairing code.
        serverUrl: server.tunnel ? null : server.url,
        remoteTicket: server.tunnel ? (server.code ?? null) : null,
        tunnelUrl: server.tunnel ? server.url : null,
      });
      return server.health.first_run || server.invite ? "/register" : "/login";
    },
    [session, api, queryClient],
  );

  return { checking, problem, checked, check, checkInput, confirm, reset };
}

/** Where a link leads. */
export function candidate(link: ServerLink): Candidate {
  return {
    urls: link.server ? serverUrls(link.server) : [],
    code: link.code,
    invite: link.invite,
  };
}

async function throughTunnel(
  code: string,
  open: (ticket: string) => Promise<string>,
): Promise<CheckResult> {
  try {
    const url = await open(code);
    const answer: ProbeAnswer = await fetchProbe(url, 15_000);
    const read = readHealth(answer);
    if ("health" in read) return { ok: { url, tunnel: true, health: read.health } };
    return { problem: read.problem === "too_old" ? "too_old" : "tunnel" };
  } catch {
    return { problem: "tunnel" };
  }
}

/**
 * A `homy://connect` link to this server for another device: its address and pairing code, and an
 * invitation. Null when nothing in it would lead there (this computer's own address, no tunnel).
 * `ticket`: the pairing code, for a page that knows it before the others.
 */
export function useAppLink(invite?: string, ticket?: string | null): string | null {
  const serverUrl = useSession((s) => s.serverUrl);
  const info = useConnectInfo().data;
  const server = info?.public_url ?? (serverUrl && !isThisComputer(serverUrl) ? serverUrl : null);
  const code = ticket === undefined ? info?.ticket : ticket;
  if (!server && !code) return null;
  return buildServerLink({ server: server ?? undefined, code: code ?? undefined, invite });
}

function isThisComputer(url: string): boolean {
  const { hostname } = new URL(url);
  return isHomeHost(hostname) && /^(localhost|127\..*|\[::1\])$/.test(hostname);
}
