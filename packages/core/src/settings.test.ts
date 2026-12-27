import { describe, expect, it } from "vitest";
import {
  legacySettingsTab,
  resolveSettingsSection,
  type SettingsContext,
  settingsSections,
} from "./settings";

const ctx = (over: Partial<SettingsContext> = {}): SettingsContext => ({
  role: "owner",
  apps: ["money", "documents", "calendar", "photos"],
  phoneBackup: false,
  guest: false,
  appsWithPreferences: ["documents", "photos", "calendar"],
  appsWithSettings: ["documents", "photos", "calendar"],
  ...over,
});

describe("settingsSections", () => {
  it("gives the owner every household section, then the apps", () => {
    expect(settingsSections("household", ctx())).toEqual([
      "general",
      "members",
      "apps",
      "channels",
      "ai",
      "categories",
      "storage",
      "logs",
      "documents",
      "calendar",
      "photos",
    ]);
  });

  it("gives an admin everything but Storage and Logs", () => {
    expect(settingsSections("household", ctx({ role: "admin" }))).not.toContain("logs");
    expect(settingsSections("household", ctx({ role: "admin" }))).not.toContain("storage");
    expect(settingsSections("household", ctx({ role: "admin" }))).toContain("ai");
  });

  it("gives a plain member a minimal household group", () => {
    expect(settingsSections("household", ctx({ role: "member" }))).toEqual([
      "general",
      "members",
      "categories",
    ]);
  });

  it("hides Categories without Money and phone backup without a phone", () => {
    expect(settingsSections("household", ctx({ apps: [] }))).not.toContain("categories");
    expect(settingsSections("you", ctx())).not.toContain("devices");
    expect(settingsSections("you", ctx({ phoneBackup: true }))).toContain("devices");
  });

  it("hides connected accounts from a guest, who can't connect any", () => {
    expect(settingsSections("you", ctx())).toContain("connections");
    expect(settingsSections("you", ctx({ role: "member", guest: true }))).not.toContain("data");
    expect(settingsSections("you", ctx({ role: "member", guest: true }))).not.toContain(
      "connections",
    );
  });

  it("lists my preferences for the apps that are on", () => {
    expect(settingsSections("you", ctx({ apps: ["photos"] }))).toEqual([
      "preferences",
      "digest",
      "usage",
      "connections",
      "messaging",
      "spaces",
      "data",
      "links",
      "tokens",
      "photos",
    ]);
  });
});

describe("resolveSettingsSection", () => {
  it("sends Email addresses, now connected accounts, to Connected accounts", () => {
    expect(resolveSettingsSection("you", "email", ctx())).toBe("connections");
  });
});

describe("legacySettingsTab", () => {
  it("sends personal tabs to You", () => {
    expect(legacySettingsTab("account", ctx())).toEqual({ group: "you", section: "preferences" });
    expect(legacySettingsTab("email", ctx())).toEqual({ group: "you", section: "connections" });
    expect(legacySettingsTab(undefined, ctx())).toEqual({ group: "you", section: "preferences" });
  });

  it("sends Channels by role", () => {
    expect(legacySettingsTab("channels", ctx())).toEqual({
      group: "household",
      section: "channels",
    });
    expect(legacySettingsTab("channels", ctx({ role: "member" }))).toEqual({
      group: "you",
      section: "messaging",
    });
  });

  it("sends household tabs to Household, or its first section when hidden", () => {
    expect(legacySettingsTab("household", ctx())).toEqual({
      group: "household",
      section: "general",
    });
    expect(legacySettingsTab("ai", ctx())).toEqual({ group: "household", section: "ai" });
    expect(legacySettingsTab("storage", ctx({ role: "member" }))).toEqual({
      group: "household",
      section: "general",
    });
  });
});
