import type { Page } from "@playwright/test";

declare global {
  interface Window {
    /** Read by the app at startup instead of the native plugin. */
    __HOMY_FAKE_PHONE__?: Record<string, (...args: never[]) => Promise<unknown>>;
  }
}

export interface FakeAsset {
  id: string;
  folder: string;
  name: string;
  type: string;
  /** The file, base64. */
  b64: string;
  screenshot?: boolean;
}

export interface FakePhoneOptions {
  folders: { id: string; name: string; kind: "library" | "smart" | "album" }[];
  assets: FakeAsset[];
  platform?: "ios" | "android";
}

/**
 * A phone stand-in for the web build: it plays the native plugin's part (`homy-photos`) and backs
 * up with the same protocol (check by SHA-256, resumable uploads in two parts, then the asset). Its
 * iPhone sends the second part the way iOS sends a large rest from a background session.
 * Its state lives in sessionStorage, so it survives reloads.
 */
export async function fakePhone(page: Page, options: FakePhoneOptions) {
  await page.addInitScript((o: FakePhoneOptions) => {
    type Run = {
      running: boolean;
      phase: string;
      total: number;
      done: number;
      failed: number;
      lastRun?: string;
      lastError?: string;
    };
    type Config = { serverUrl: string; token: string; deviceId: string };
    const saved = sessionStorage.getItem("fakePhone");
    const state: {
      permission: string;
      config: Config | null;
      lastDevice?: string;
      run: Run;
      deleted: string[];
    } = saved
      ? JSON.parse(saved)
      : {
          permission: "prompt",
          config: null,
          run: { running: false, phase: "idle", total: 0, done: 0, failed: 0 },
          deleted: [],
        };
    const save = () => sessionStorage.setItem("fakePhone", JSON.stringify(state));
    const bytes = (b64: string) => Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
    const hex = async (b: Uint8Array) =>
      [...new Uint8Array(await crypto.subtle.digest("SHA-256", b))]
        .map((x) => x.toString(16).padStart(2, "0"))
        .join("");
    const live = () => o.assets.filter((a) => !state.deleted.includes(a.id));
    async function req(method: string, path: string, body?: unknown, headers = {}) {
      const c = state.config as Config;
      const raw = body instanceof Uint8Array;
      const r = await fetch(c.serverUrl + path, {
        method,
        headers: {
          authorization: `Bearer ${c.token}`,
          ...(raw
            ? { "content-type": "application/octet-stream" }
            : body
              ? { "content-type": "application/json" }
              : {}),
          ...headers,
        },
        body: raw ? (body as BodyInit) : body ? JSON.stringify(body) : undefined,
      });
      const json = await r.json().catch(() => null);
      if (!r.ok) throw new Error(json?.error?.message ?? String(r.status));
      return json;
    }
    async function run() {
      state.run = { running: true, phase: "scanning", total: 0, done: 0, failed: 0 };
      try {
        const id = (state.config as Config).deviceId;
        const device = await req("GET", `/api/devices/${id}`);
        const rules: { folder_id: string; enabled: boolean }[] = await req(
          "GET",
          `/api/devices/${id}/folders`,
        );
        const work: { a: FakeAsset; folder: string }[] = [];
        const seen = new Set<string>();
        for (const f of rules.filter((r) => r.enabled).map((r) => r.folder_id))
          for (const a of live())
            if (a.folder === f && !seen.has(a.id)) {
              seen.add(a.id);
              if (a.type.startsWith("video/") && !device.settings.videos) continue;
              work.push({ a, folder: f });
            }
        state.run.total = work.length;
        state.run.phase = "uploading";
        const items = await Promise.all(
          work.map(async (w) => ({ ...w, data: bytes(w.a.b64), sha: await hex(bytes(w.a.b64)) })),
        );
        const checked = await req("POST", `/api/devices/${id}/assets/check`, {
          assets: items.map((w) => ({ local_id: w.a.id, sha256: w.sha })),
        });
        for (const w of items) {
          const st = checked.items.find((i: { local_id: string }) => i.local_id === w.a.id).status;
          if (!["backed_up", "duplicate", "deleted"].includes(st)) {
            const up = await req("POST", "/api/uploads", {
              filename: w.a.name,
              mime: w.a.type,
              size: w.data.length,
              sha256: w.sha,
            });
            const half = Math.ceil(w.data.length / 2);
            await req("PATCH", `/api/uploads/${up.id}`, w.data.slice(0, half), {
              "upload-offset": "0",
            });
            // iOS hands the rest of a file to a background session: one streamed request.
            const rest = o.platform === "android" ? "PATCH" : "PUT";
            await req(
              rest,
              `/api/uploads/${up.id}${rest === "PUT" ? "/rest" : ""}`,
              w.data.slice(half),
              {
                "upload-offset": String(half),
              },
            );
            await req("POST", `/api/devices/${id}/assets`, {
              upload_id: up.id,
              local_id: w.a.id,
              folder_id: w.folder,
              sort: w.a.screenshot ? "screenshot" : "photo",
            });
          }
          state.run.done++;
        }
        await req("PATCH", `/api/devices/${id}`, { pending: 0, failed: 0, synced: true });
        state.run.phase = "done";
      } catch (e) {
        state.run.lastError = String(e);
        state.run.failed++;
      }
      state.run.running = false;
      state.run.lastRun = new Date().toISOString();
      save();
    }
    window.__HOMY_FAKE_PHONE__ = {
      info: async () => ({
        name: "Test iPhone",
        model: "iPhone",
        platform: o.platform ?? "ios",
        appVersion: "1.0",
      }),
      status: async () => ({
        permission: state.permission as "granted",
        configured: !!state.config,
        deviceId: state.config?.deviceId ?? state.lastDevice ?? null,
        backup: state.run as never,
      }),
      requestPermission: async () => {
        state.permission = "granted";
        save();
        return "granted";
      },
      folders: async () =>
        o.folders.map((f) => ({ ...f, count: live().filter((a) => a.folder === f.id).length })),
      configure: async (c: Config | null) => {
        state.config = c;
        if (c) state.lastDevice = c.deviceId;
        save();
      },
      sync: async () => {
        if (state.run.running || !state.config) return false;
        void run();
        return true;
      },
      free: async (ids: string[]) => {
        const known = ids.filter((i) => o.assets.some((a) => a.id === i));
        state.deleted.push(...known);
        save();
        return known;
      },
    };
  }, options);
}

/** What the fake phone holds, deleted assets left out. */
export async function phoneState(page: Page) {
  return page.evaluate(() => JSON.parse(sessionStorage.getItem("fakePhone") ?? "null"));
}
