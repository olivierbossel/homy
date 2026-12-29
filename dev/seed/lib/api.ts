// A small client for the Homy API, the same calls the apps make.

/** A row the API returns: always an id, the rest as the route documents it. */
export type Row = { id: string; [key: string]: unknown };

export interface FileBody {
  name: string;
  type: string;
  bytes: Uint8Array | string;
}

let base = "http://127.0.0.1:8787";

export function setApiBase(url: string) {
  base = url.replace(/\/$/, "");
}

export function apiBase(): string {
  return base;
}

export class ApiError extends Error {
  status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

async function send<T>(
  method: string,
  path: string,
  token: string | undefined,
  body?: unknown,
): Promise<T> {
  const r = await fetch(base + path, {
    method,
    headers: {
      ...(body === undefined ? {} : { "content-type": "application/json" }),
      ...(token ? { authorization: `Bearer ${token}` } : {}),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await r.text();
  if (!r.ok) throw new ApiError(r.status, `${method} ${path} → ${r.status} ${text.slice(0, 300)}`);
  return (text ? JSON.parse(text) : null) as T;
}

/** The API as one member (`token`), or anonymously. */
export interface Client {
  get<T = Row>(path: string): Promise<T>;
  post<T = Row>(path: string, body?: unknown): Promise<T>;
  put<T = Row>(path: string, body?: unknown): Promise<T>;
  patch<T = Row>(path: string, body?: unknown): Promise<T>;
  del(path: string): Promise<void>;
  /** A multipart upload: `file` plus text `fields`. */
  upload<T = Row>(
    path: string,
    file: FileBody,
    fields?: Record<string, string>,
    method?: "POST" | "PUT",
  ): Promise<T>;
}

export function client(token?: string): Client {
  return {
    get: (path) => send("GET", path, token),
    post: (path, body = {}) => send("POST", path, token, body),
    put: (path, body = {}) => send("PUT", path, token, body),
    patch: (path, body = {}) => send("PATCH", path, token, body),
    del: async (path) => {
      await send("DELETE", path, token);
    },
    upload: async (path, file, fields = {}, method = "POST") => {
      const form = new FormData();
      for (const [k, v] of Object.entries(fields)) form.append(k, v);
      form.append(
        "file",
        new Blob([file.bytes as Uint8Array<ArrayBuffer> | string], { type: file.type }),
        file.name,
      );
      const r = await fetch(base + path, {
        method,
        headers: token ? { authorization: `Bearer ${token}` } : {},
        body: form,
      });
      const text = await r.text();
      if (!r.ok)
        throw new ApiError(r.status, `${method} ${path} → ${r.status} ${text.slice(0, 300)}`);
      return text ? JSON.parse(text) : null;
    },
  };
}

/** Waits until `check` returns something truthy, or fails after `timeoutMs`. */
export async function until<T>(
  what: string,
  check: () => Promise<T | null | undefined | false>,
  timeoutMs = 60_000,
): Promise<T> {
  const end = Date.now() + timeoutMs;
  for (;;) {
    const v = await check().catch(() => null);
    if (v) return v;
    if (Date.now() > end) throw new Error(`timed out waiting for ${what}`);
    await new Promise((r) => setTimeout(r, 500));
  }
}
