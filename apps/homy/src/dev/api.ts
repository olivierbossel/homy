// The fakes' `/dev/` API (scripts/fakes/dev.mjs).
import { useHomy, useMe, useSession } from "@homy/core";
import { useQuery } from "@tanstack/react-query";
import { type Simulation, simulatedStorage, simulation } from "./simulation";

export const FAKES_URL = import.meta.env.VITE_HOMY_DEV_FAKES ?? "http://127.0.0.1:8781";

/** `homy.dev-tools` = `on` or `off` in the browser's storage overrides the default. */
export const toolsOn =
  (window.localStorage.getItem("homy.dev-tools") ?? import.meta.env.VITE_HOMY_DEV_TOOLS ?? "on") ===
  "on";

export type Channel = "whatsapp" | "telegram";

export interface SentFile {
  id: string;
  name: string;
  type: string;
}

export interface ChatMessage {
  /** When, in ms; also identifies the message in its chat. */
  at: number;
  from: "member" | "homy";
  text: string;
  format?: "html" | "plain" | "whatsapp";
  files?: SentFile[];
}

export interface ChatState {
  phone: string;
  configured: boolean;
  linked: boolean;
  typing: boolean;
  messages: ChatMessage[];
}

export interface MailMessage {
  at: number;
  from: string;
  subject: string;
  text: string;
  attachments: string[];
}

export type Outage = "telegram" | "whatsapp" | "mailbox" | "mail";

export interface DevState {
  ai: boolean;
  failures: Outage[];
  channels_allowed: boolean;
  channels: Record<Channel, ChatState>;
  mail: {
    address: string;
    connected: boolean;
    password: string;
    imap_port: number;
    smtp_port: number;
    messages: MailMessage[];
  };
}

async function call<T>(path: string, body?: unknown): Promise<T> {
  const r = await fetch(`${FAKES_URL}/dev/${path}`, {
    method: body === undefined ? "GET" : "POST",
    headers: body === undefined ? undefined : { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const json = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(json.error ?? `The fake services answered ${r.status}`);
  return json as T;
}

export const devGet = <T>(path: string) => call<T>(path);
export const devPost = <T = unknown>(path: string, body: unknown) => call<T>(path, body);

export const openSession = (s: Simulation) => devPost<{ token: string }>("sessions", s);

/** The data of an API answer, or an error with Homy's own words. */
export function answered<T>({ data, error }: { data?: T; error?: unknown }): T {
  if (error === undefined) return data as T;
  const said = (error as { error?: { message?: string } } | null)?.error?.message;
  throw new Error(said ?? "Homy refused it");
}

const port = (url: string | null) => {
  try {
    return url ? new URL(url).port : null;
  } catch {
    return null;
  }
};

/** Whether the fakes run, next to the API this app talks to. */
export function useFakes() {
  const server = useSession((s) => s.serverUrl);
  const status = useQuery({
    queryKey: ["dev", "status"],
    queryFn: () => devGet<{ api: string }>("status"),
    retry: false,
    refetchInterval: 30_000,
  });
  return !!status.data && port(status.data.api) === port(server);
}

export function useIdentity(): Simulation | null {
  const me = useMe().data;
  return me?.current_household_id ? { user: me.user.id, household: me.current_household_id } : null;
}

export function useDevState(who: Simulation, live: boolean) {
  return useQuery({
    queryKey: ["dev", "state", who.household, who.user],
    queryFn: () => devGet<DevState>(`state?household=${who.household}&user=${who.user}`),
    refetchInterval: live ? 1000 : 5000,
    staleTime: 0,
  });
}

/** Refreshes the devices now instead of at the next poll. */
export function useRefresh() {
  const { queryClient } = useHomy();
  return () => queryClient.invalidateQueries({ queryKey: ["dev", "state"] });
}

export const readFile = (file: File) =>
  new Promise<{ name: string; type: string; base64: string }>((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(reader.error);
    reader.onload = () =>
      resolve({
        name: file.name,
        type: file.type || "application/octet-stream",
        base64: String(reader.result).split(",")[1] ?? "",
      });
    reader.readAsDataURL(file);
  });

/** Before the app starts: signs a simulated tab in, unless it already is. */
export async function startSimulation(defaultServer: string | undefined) {
  if (!simulation || !simulatedStorage) return;
  const saved = JSON.parse(simulatedStorage.getItem("homy.session") ?? "null");
  if (saved?.token) return;
  // The same server as the tab it was opened from.
  const owner = JSON.parse(window.localStorage.getItem("homy.session") ?? "null");
  const { token } = await openSession(simulation);
  simulatedStorage.setItem(
    "homy.session",
    JSON.stringify({
      serverUrl: owner?.serverUrl ?? defaultServer,
      token,
      householdId: simulation.household,
    }),
  );
}
