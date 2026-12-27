import createClient, { type Middleware } from "openapi-fetch";
import type { components, paths } from "./schema";

export type { components, paths };
export type Schemas = components["schemas"];

export type ApiErrorBody = Schemas["ErrorBody"];

/** Error thrown for any non-2xx API response. */
export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string,
    message: string,
    /** What the server's logs keep this request under. */
    public traceId: string | null = null,
  ) {
    super(message);
    this.name = "ApiError";
  }
}

export interface ApiClientOptions {
  baseUrl: string;
  /** Returns the current bearer token, if any. */
  getToken: () => string | null | undefined;
  /** Returns the household to act on, if any. */
  getHouseholdId?: () => string | null | undefined;
  /** Called when the server rejects the token (401). */
  onUnauthorized?: () => void;
  /** Called for each answer, with its trace in the server's logs. */
  onAnswer?: (a: { method: string; route: string; status: number; trace: string | null }) => void;
  fetch?: typeof globalThis.fetch;
}

const TRACE = "x-trace-id";

export function createApiClient(opts: ApiClientOptions) {
  const client = createClient<paths>({ baseUrl: opts.baseUrl, fetch: opts.fetch });
  const auth: Middleware = {
    onRequest({ request }) {
      const token = opts.getToken();
      if (token) request.headers.set("Authorization", `Bearer ${token}`);
      const household = opts.getHouseholdId?.();
      if (household) request.headers.set("X-Household-Id", household);
      return request;
    },
    onResponse({ request, response, schemaPath }) {
      opts.onAnswer?.({
        method: request.method,
        route: schemaPath,
        status: response.status,
        trace: response.headers.get(TRACE),
      });
      if (response.status === 401) opts.onUnauthorized?.();
      return response;
    },
  };
  client.use(auth);
  return client;
}

export type ApiClient = ReturnType<typeof createApiClient>;

/** Unwrap an openapi-fetch result: return data or throw an {@link ApiError}. */
export function unwrap<T>(result: { data?: T; error?: unknown; response: Response }): T {
  if (result.error !== undefined || !result.response.ok) {
    const body = result.error as Partial<ApiErrorBody> | undefined;
    throw new ApiError(
      result.response.status,
      body?.error?.code ?? "unknown",
      body?.error?.message ?? result.response.statusText,
      result.response.headers.get(TRACE),
    );
  }
  return result.data as T;
}
