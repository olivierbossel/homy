import { describe, expect, it } from "vitest";
import { isLocalProvider } from "./ai";

describe("isLocalProvider", () => {
  it("is true for servers at home", () => {
    expect(isLocalProvider({ kind: "ollama" })).toBe(true);
    for (const base_url of [
      "http://localhost:1234/v1",
      "http://192.168.1.4:1234/v1",
      "http://172.20.0.2/v1",
      "http://nas.local/v1",
      "http://ollama:11434",
      "http://[::1]:1234/v1",
    ])
      expect(isLocalProvider({ kind: "compatible", base_url }), base_url).toBe(true);
  });

  it("is false for online services", () => {
    expect(isLocalProvider({ kind: "claude" })).toBe(false);
    expect(isLocalProvider({ kind: "openai", base_url: "http://localhost/v1" })).toBe(false);
    for (const base_url of ["https://api.mistral.ai/v1", "https://172.200.0.1/v1", "nope"])
      expect(isLocalProvider({ kind: "compatible", base_url }), base_url).toBe(false);
    expect(isLocalProvider({ kind: "ollama", base_url: "https://ollama.com" })).toBe(false);
  });
});
