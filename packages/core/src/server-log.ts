// The lines that homy-server writes (Rust's `tracing`), as Homy Server shows them.

export type ServerLogLevel = "error" | "warn" | "info" | "debug" | "trace";
export type ServerLogFilter = "all" | "warnings" | "errors";

export interface ServerLogLine {
  text: string;
  /** Of the line before when it has none: the rest of a message, a stack. */
  level: ServerLogLevel | null;
}

const LEVEL = /^(?:\d{4}-\d\d-\d\dT\S+\s+)?(ERROR|WARN|INFO|DEBUG|TRACE)\s/;

export function parseServerLog(lines: string[]): ServerLogLine[] {
  let level: ServerLogLevel | null = null;
  return lines.map((text) => {
    const own = LEVEL.exec(text)?.[1];
    if (own) level = own.toLowerCase() as ServerLogLevel;
    return { text, level };
  });
}

/** Lines without any level always show: a panic before the logs begin is one. */
export function filterServerLog(lines: ServerLogLine[], filter: ServerLogFilter): ServerLogLine[] {
  if (filter === "all") return lines;
  return lines.filter(
    ({ level }) =>
      level === null || level === "error" || (filter === "warnings" && level === "warn"),
  );
}
