import { describe, expect, it } from "vitest";
import { frameName, readSimulation, scoped, simulationUrl } from "./simulation";

const memory = () => {
  const m = new Map<string, string>();
  return {
    map: m,
    getItem: (k: string) => m.get(k) ?? null,
    setItem: (k: string, v: string) => void m.set(k, v),
    removeItem: (k: string) => void m.delete(k),
  };
};
const fanny = { user: "u-fanny", household: "h-1" };

describe("who a window simulates", () => {
  it("is nobody by default", () => {
    expect(readSimulation({ name: "", framed: false, search: "", tab: memory() })).toBeNull();
  });
  it("comes from the address, then stays for the tab", () => {
    const tab = memory();
    const search = simulationUrl(fanny).slice(1);
    expect(readSimulation({ name: "", framed: false, search, tab })).toEqual(fanny);
    expect(readSimulation({ name: "", framed: false, search: "", tab })).toEqual(fanny);
  });
  it("comes from a frame's name, whatever the page around it is", () => {
    const tab = memory();
    const name = frameName(fanny);
    expect(readSimulation({ name, framed: true, search: "", tab })).toEqual(fanny);
    expect(readSimulation({ name: "other", framed: true, search: "", tab })).toBeNull();
    expect(readSimulation({ name, framed: false, search: "", tab })).toBeNull();
    expect(tab.map.size).toBe(0);
  });
});

describe("a simulated member's storage", () => {
  it("is kept apart from another's", () => {
    const base = memory();
    const a = scoped(base, fanny);
    const b = scoped(base, { user: "u-gisele", household: "h-1" });
    a.setItem("homy.language", "fr");
    expect(a.getItem("homy.language")).toBe("fr");
    expect(b.getItem("homy.language")).toBeNull();
    expect(base.getItem("homy.language")).toBeNull();
    a.removeItem("homy.language");
    expect(base.map.size).toBe(0);
  });
});
