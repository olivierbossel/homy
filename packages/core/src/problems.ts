import { ApiError, type Schemas } from "@homy/api-client";
import type { SessionStore } from "./session";
import type { KeyValueStorage } from "./storage";

/** What the app knows of itself, for its errors and for reports. */
export interface AppInfo {
  version: string;
  platform: "web" | "desktop" | "ios" | "android";
  /** The pattern of the screen showing now (`/documents/$id`), never its address, and its app. */
  screen: () => { path: string | null; app: string | null };
}

export type ProblemKind = Schemas["AppErrorKind"];
type Sent = Schemas["AppErrors"];

interface Waiting {
  kind: ProblemKind;
  message: string;
  name: string;
  stack: string[];
  screen: string | null;
  app: string | null;
  traces: string[];
  times: number;
  at: number;
  /** The household it happened in: it waits until that one is open again. */
  household: string | null;
}

const KEY = "homy.problems";
const MAX_WAITING = 20;
const MAX_TRACES = 10;
/** The same error within this time is not sent again. */
const SAME = 60_000;
/** How long after a failure an error message still speaks of it. */
const JUST_NOW = 2_000;

/** A request that never got an answer: the server or the network is away. */
function unreachable(err: unknown): boolean {
  return (
    err instanceof Error &&
    (err.name === "AbortError" ||
      (err instanceof TypeError &&
        /^(failed to fetch|load failed|network ?error|networkerror when)/i.test(err.message) &&
        !/module/i.test(err.message)))
  );
}

/** The frames of a stack, without the address of the server they were loaded from. */
export function frames(stack: string | undefined): string[] {
  return (stack ?? "")
    .split("\n")
    .filter((l) => /:\d+:\d+\)?$/.test(l.trim()))
    .slice(0, 30)
    .map((l) =>
      l
        .trim()
        .replace(/[a-z][a-z0-9+.-]*:\/\/[^/\s)]*/i, "")
        .replace(/\?[^\s:)]*/, ""),
    );
}

/**
 * Collects what breaks in the app and sends it to the server's logs, and remembers what the app
 * did just before, for a report. Failed requests aren't sent: the server has them already.
 */
export function createProblems(
  info: AppInfo,
  storage: KeyValueStorage,
  now: () => number = Date.now,
) {
  let waiting: Waiting[] = [];
  let traces: string[] = [];
  let failedAt = Number.NEGATIVE_INFINITY;
  let session: SessionStore | null = null;
  let send: ((body: Sent) => Promise<number>) | null = null;
  let sending = false;
  const seen = new WeakSet<object>();
  const sentAt = new Map<string, number>();
  const same = (w: Pick<Waiting, "kind" | "message" | "screen">) =>
    `${w.kind}\n${w.message}\n${w.screen}`;

  const loaded = Promise.resolve()
    .then(() => storage.getItem(KEY))
    .then((raw) => {
      if (raw) waiting = [...(JSON.parse(raw) as Waiting[]), ...waiting].slice(-MAX_WAITING);
    })
    .catch(() => {});
  // Only once what was saved is read: it would be lost, or read back twice.
  const save = () =>
    void loaded.then(() => storage.setItem(KEY, JSON.stringify(waiting))).catch(() => {});

  async function flush() {
    await loaded;
    const s = session?.getState();
    if (sending || !send || !s?.token) return;
    const batch = waiting.filter((w) => !w.household || w.household === s.householdId);
    if (batch.length === 0) return;
    sending = true;
    let done = false;
    try {
      const status = await send({
        version: info.version,
        platform: info.platform,
        errors: batch.map(({ at, household: _, ...w }) => ({
          ...w,
          ago: Math.max(0, Math.round((now() - at) / 1000)),
        })),
      });
      // Refused is refused: sending the same again would not help.
      if (status < 500) {
        waiting = waiting.filter((w) => !batch.includes(w));
        save();
        done = true;
      }
    } catch {
      // Still away: they wait for the server's next answer.
    } finally {
      sending = false;
    }
    // What broke meanwhile.
    if (done) void flush();
  }

  return {
    info,

    /** Use this session and this way to send, which answers the status. */
    connect(to: SessionStore, by: (body: Sent) => Promise<number>) {
      session = to;
      send = by;
      return to.subscribe((s, before) => {
        // What one member's app did isn't the next one's.
        if (before.token && !s.token) {
          waiting = [];
          traces = [];
          save();
        }
      });
    },

    /** The server answered: remember what for, and send what waits. */
    heard(a: { method: string; status: number; trace: string | null }) {
      const reads = a.method === "GET" || a.method === "HEAD";
      // Reads that went well leave nothing in the logs.
      if (a.trace && (!reads || a.status >= 400)) traces = [...traces, a.trace].slice(-MAX_TRACES);
      if (a.status < 500 && waiting.length > 0) void flush();
    },

    /** Something broke in the app. */
    capture(kind: ProblemKind, err: unknown) {
      if (typeof err === "object" && err !== null) {
        if (seen.has(err)) return;
        seen.add(err);
      }
      if (kind !== "crash" && (err instanceof ApiError || unreachable(err))) return;
      const e = err instanceof Error ? err : null;
      const message =
        err instanceof ApiError
          ? `${err.status} ${err.code}`
          : e
            ? e.message
            : typeof err === "string"
              ? err
              : "not an error";
      if (/ResizeObserver loop|^Script error/.test(message)) return;
      failedAt = now();
      const { path, app } = info.screen();
      const w: Waiting = {
        kind,
        message: message.slice(0, 500),
        name: e?.name ?? "",
        stack: frames(e?.stack),
        screen: path,
        app,
        traces: [...traces],
        times: 1,
        at: now(),
        household: session?.getState().householdId ?? null,
      };
      const key = same(w);
      const twin = waiting.find((o) => same(o) === key);
      if (twin) twin.times += 1;
      else if (now() - (sentAt.get(key) ?? Number.NEGATIVE_INFINITY) < SAME) return;
      else {
        waiting = [...waiting, w].slice(-MAX_WAITING);
        sentAt.set(key, now());
      }
      save();
      void flush();
    },

    /** A query or a change failed. */
    failed(err: unknown) {
      if (err instanceof ApiError) {
        if (err.status >= 500) failedAt = now();
      } else this.capture("request", err);
    },

    /** Whether something failed just now that the member couldn't expect. */
    justFailed: () => now() - failedAt < JUST_NOW,

    /** What the app did just before, oldest first. */
    traces: (): readonly string[] => traces,

    flush,
  };
}

export type Problems = ReturnType<typeof createProblems>;
