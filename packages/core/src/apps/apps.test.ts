import { describe, expect, it } from "vitest";
import { APP_IDS, toggleApp } from "./index";

describe("toggleApp", () => {
  it("turns required apps on with an app", () => {
    const off = APP_IDS.filter((a) => a !== "budget" && a !== "accounts");
    expect(toggleApp(off, "budget", true)).toEqual([...APP_IDS]);
  });

  it("turns dependent apps off with an app", () => {
    const next = toggleApp(APP_IDS, "accounts", false);
    expect(next).not.toContain("accounts");
    expect(next).not.toContain("budget");
    expect(next).toContain("invoices");
  });

  it("keeps navigation order", () => {
    expect(toggleApp(["shopping"], "invoices", true)).toEqual(["invoices", "shopping"]);
  });
});
