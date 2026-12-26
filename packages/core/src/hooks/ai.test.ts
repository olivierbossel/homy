import type { Schemas } from "@homy/api-client";
import { describe, expect, it } from "vitest";
import {
  type AiSettings,
  aiChoices,
  isLocalProvider,
  providerChoice,
  suggestsProvider,
} from "./ai";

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

type State = Schemas["CapabilityState"];
const state = (over: Partial<State>): State => ({
  capability: "photo_vision",
  source: "local",
  provider_id: null,
  provider_model: null,
  model_id: "tiny",
  sources: ["simple", "local", "default", "provider", "off"],
  ready: true,
  server_ready: false,
  default_model: "tiny",
  recommended: { kind: "openai", model: "good" },
  ...over,
});
const provider = (over: Partial<Schemas["AiProviderInfo"]>): Schemas["AiProviderInfo"] => ({
  id: "p",
  kind: "openai",
  name: "Mine",
  model: "own",
  embed_model: null,
  base_url: null,
  has_api_key: true,
  ...over,
});
const model = (id: string): Schemas["LocalChoice"] => ({
  id,
  name: id,
  capabilities: ["image_search"],
  default_for: [],
  commercial_use: true,
  size: 1,
  status: "ready",
  bytes_done: 1,
});
const settings = (over: Partial<AiSettings>): AiSettings => ({
  providers: [],
  capabilities: [],
  server_default: {
    provider: "claude",
    model: "m",
    ready: false,
    embeddings: false,
    embed_model: null,
  },
  local_models: [model("big"), model("tiny")],
  ...over,
});

describe("aiChoices", () => {
  it("puts the recommended model first and keeps empty places", () => {
    const c = aiChoices(settings({}), state({}));
    expect(c.places).toEqual(["simple", "local", "online", "off"]);
    expect(c.place).toBe("local");
    expect(c.local.map((o) => o.key)).toEqual(["local:tiny", "local:big"]);
    expect(c.current).toBe("local:tiny");
    expect(c.online).toEqual([]);
  });

  it("offers a service with the recommended model, then with its own", () => {
    const c = aiChoices(
      settings({ providers: [provider({}), provider({ id: "o", kind: "ollama" })] }),
      state({ source: "provider", provider_id: "p", model_id: null }),
    );
    expect(c.online.map((o) => [o.service?.model, o.recommended])).toEqual([
      ["good", true],
      ["own", false],
    ]);
    expect(c.place).toBe("online");
    expect(c.current).toBe("provider:p");
    // One at home is not online.
    expect(c.local.map((o) => o.key)).toContain("provider:o");
  });

  it("keeps a model in use that Homy no longer recommends", () => {
    const c = aiChoices(
      settings({ providers: [provider({})] }),
      state({ source: "provider", provider_id: "p", provider_model: "old", model_id: null }),
    );
    expect(c.online.find((o) => o.key === c.current)?.service?.model).toBe("old");
  });

  it("names the operator's service where it runs", () => {
    const sd = { ready: true, embeddings: false, embed_model: null, model: "m" };
    const chat = state({
      capability: "chat",
      source: "default",
      model_id: null,
      server_ready: true,
      sources: ["default", "provider", "off"],
      recommended: null,
    });
    const claude = settings({ server_default: { ...sd, provider: "claude" } });
    expect(aiChoices(claude, chat).place).toBe("online");
    const ollama = settings({ server_default: { ...sd, provider: "ollama" } });
    expect(aiChoices(ollama, chat).place).toBe("local");
  });

  it("lets only services that listen take voice, with the model that listens", () => {
    const voice = state({
      capability: "voice",
      source: "simple",
      model_id: null,
      default_model: null,
      sources: ["simple", "local", "default", "provider"],
      recommended: { kind: "openai", model: "gpt-transcribe" },
    });
    const c = aiChoices(
      settings({
        providers: [
          provider({ id: "o", kind: "openai" }),
          provider({ id: "home", kind: "compatible", base_url: "http://localhost:1234/v1" }),
          provider({ id: "c", kind: "claude" }),
          provider({ id: "l", kind: "ollama" }),
        ],
      }),
      voice,
    );
    expect(c.places).toEqual(["simple", "local", "online"]);
    expect(c.online.map((o) => o.service?.model)).toEqual(["gpt-transcribe"]);
    expect(c.local.map((o) => [o.key, o.service?.model])).toEqual([["provider:home", "whisper-1"]]);
  });

  it("gives faces and photos to sort out no online place", () => {
    const faces = state({ capability: "faces", sources: ["simple", "local", "off"] });
    expect(aiChoices(settings({}), faces).places).toEqual(["simple", "local", "off"]);
    // What understands photos can compare them; until then the way without AI is used.
    const c = aiChoices(
      settings({}),
      state({
        capability: "photo_quality",
        source: "simple",
        model_id: null,
        default_model: null,
        sources: ["simple", "local"],
      }),
    );
    expect(c.places).toEqual(["simple", "local"]);
    expect(c.place).toBe("simple");
    expect(c.local.length).toBeGreaterThan(0);
  });
});

describe("a provider just added", () => {
  it("is suggested where it is the recommended service, with the recommended model", () => {
    expect(suggestsProvider(provider({}), state({}))).toBe(true);
    expect(suggestsProvider(provider({ kind: "claude" }), state({}))).toBe(false);
    expect(providerChoice(provider({}), state({})).provider_model).toBe("good");
    expect(providerChoice(provider({ kind: "claude" }), state({})).provider_model).toBeNull();
  });

  it("at home, is suggested for words, not for photos", () => {
    const home = provider({ kind: "ollama" });
    expect(suggestsProvider(home, state({ capability: "chat" }))).toBe(true);
    expect(suggestsProvider(home, state({}))).toBe(false);
    // The model on this server already searches documents.
    expect(suggestsProvider(home, state({ capability: "embeddings" }))).toBe(false);
  });
});
