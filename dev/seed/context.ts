// What every seed step gets: the signed-in members and the ids earlier steps made.
import type { Client } from "./lib/api.ts";
import type { UserKey, UserSpec } from "./users.ts";

export interface Member extends UserSpec {
  key: UserKey;
  id: string;
  token: string;
  api: Client;
}

export interface Seed {
  users: Record<UserKey, Member>;
  householdId: string;
  /** Ids by name, for later steps (`space:parents`, `account:olivier-checking`…). */
  ids: Map<string, string>;
  /** Prints a step's progress. */
  log(message: string): void;
  /** Prints something the seed skipped and why. */
  warn(message: string): void;
}

/** An id an earlier step stored, or an error naming it. */
export function id(seed: Seed, name: string): string {
  const v = seed.ids.get(name);
  if (!v) throw new Error(`no id named ${name} (is the step that makes it earlier in index.ts?)`);
  return v;
}

/** A seed step: one file per app or core area, run in the order of `index.ts`. */
export type Step = (seed: Seed) => Promise<void>;
