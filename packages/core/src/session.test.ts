import { describe, expect, it } from "vitest";
import { createSessionStore, normalizeServerUrl, RECENTS_KEY } from "./session";
import { memoryStorage } from "./storage";

describe("session", () => {
  it("normalizes server urls", () => {
    expect(normalizeServerUrl("homy.local:8787/")).toBe("https://homy.local:8787");
    expect(normalizeServerUrl("http://localhost:8787")).toBe("http://localhost:8787");
  });

  it("persists and hydrates", async () => {
    const storage = memoryStorage();
    const a = createSessionStore(storage);
    await a.getState().hydrate();
    a.getState().setServerUrl("http://localhost:8787");
    a.getState().signIn("hs_x");
    const b = createSessionStore(storage);
    await b.getState().hydrate();
    expect(b.getState().token).toBe("hs_x");
    expect(b.getState().serverUrl).toBe("http://localhost:8787");
    b.getState().signOut();
    expect(b.getState().token).toBeNull();
  });

  it("forgets what the member opened when they sign out", async () => {
    const storage = memoryStorage();
    const session = createSessionStore(storage);
    session.getState().signIn("hs_x");
    await storage.setItem(RECENTS_KEY, "{}");
    session.getState().signOut();
    expect(await storage.getItem(RECENTS_KEY)).toBeNull();
  });
});
