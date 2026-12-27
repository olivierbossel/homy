import type { Schemas } from "@homy/api-client";
import type { AppId } from "./apps";

/** Settings has two groups: what only affects me, and what affects the whole household. */
export type SettingsGroup = "you" | "household";

/** My own settings, in order. Each app with personal preferences follows them. */
export const YOU_SECTIONS = [
  "preferences",
  "digest",
  "usage",
  "connections",
  "messaging",
  "spaces",
  "data",
  "links",
  "devices",
  "tokens",
] as const;

/** The household's settings, in order. Each app with household settings follows them. */
export const HOUSEHOLD_SECTIONS = [
  "general",
  "members",
  "apps",
  "channels",
  "ai",
  "categories",
  "storage",
  "logs",
] as const;

export type YouSection = (typeof YOU_SECTIONS)[number];
export type HouseholdSection = (typeof HOUSEHOLD_SECTIONS)[number];

export interface SettingsContext {
  role: Schemas["Role"] | undefined;
  /** The apps turned on for the household. */
  apps: readonly AppId[];
  /** This device or this member can back up a phone. */
  phoneBackup: boolean;
  /** A guest: no connected accounts (the server refuses them) and no phones. */
  guest: boolean;
  /** Apps that have personal preferences (their `preferences` panel). */
  appsWithPreferences: readonly AppId[];
  /** Apps that have household settings (their `settings` panel). */
  appsWithSettings: readonly AppId[];
}

export const isManager = (role: Schemas["Role"] | undefined) =>
  role === "owner" || role === "admin";

/**
 * The sections a member sees in a group: core sections first, then apps. A plain member sees
 * only General, Members and Categories (they may edit categories) in the household group.
 */
export function settingsSections(group: SettingsGroup, ctx: SettingsContext): string[] {
  const manager = isManager(ctx.role);
  if (group === "you") {
    const core = YOU_SECTIONS.filter(
      (s) =>
        (s !== "devices" || ctx.phoneBackup) &&
        ((s !== "data" && s !== "connections" && s !== "links") || !ctx.guest),
    );
    const apps = ctx.apps.filter((a) => ctx.appsWithPreferences.includes(a));
    return [...core, ...apps];
  }
  const core = HOUSEHOLD_SECTIONS.filter((s) => {
    switch (s) {
      case "general":
      case "members":
        return true;
      case "categories":
        return ctx.apps.includes("money");
      case "storage":
      case "logs":
        return ctx.role === "owner";
      default:
        return manager;
    }
  });
  const apps = manager ? ctx.apps.filter((a) => ctx.appsWithSettings.includes(a)) : [];
  return [...core, ...apps];
}

/** Sections that moved: Email addresses are connected accounts now. */
const MOVED: Record<string, string> = { email: "connections" };

/** The section to show for `group/section`: itself when the member may see it, else the first. */
export function resolveSettingsSection(
  group: SettingsGroup,
  section: string,
  ctx: SettingsContext,
): string {
  section = MOVED[section] ?? section;
  const all = settingsSections(group, ctx);
  return all.includes(section) ? section : (all[0] ?? "");
}

/** Where an old `/settings?tab=<tab>` link goes now. */
export function legacySettingsTab(
  tab: string | undefined,
  ctx: SettingsContext,
): { group: SettingsGroup; section: string } {
  switch (tab) {
    case undefined:
    case "":
    case "account":
      return { group: "you", section: "preferences" };
    case "email":
    case "connections":
    case "devices":
    case "tokens":
      return { group: "you", section: resolveSettingsSection("you", tab, ctx) };
    case "channels":
      return isManager(ctx.role)
        ? { group: "household", section: "channels" }
        : { group: "you", section: "messaging" };
    case "household":
      return { group: "household", section: "general" };
    default:
      return { group: "household", section: resolveSettingsSection("household", tab, ctx) };
  }
}
