// Development only: a tab (or a frame) signed in as another member of the household.
// "Open as…" opens `/?dev-as=<user>&dev-household=<id>`. What that tab stores goes to
// `sessionStorage`, under the member's id, so the owner's session, language and theme stay put.

export interface Simulation {
  user: string;
  household: string;
}

/** Marks the development tools: the build check (`vite.config.ts`) looks for it. */
export const MARKER = "homy.dev-sim";
/** A frame's name says who it simulates: frames of a page share their `sessionStorage`. */
const FRAME = `${MARKER}:`;

const parse = (s: string | null): Simulation | null => {
  const [user, household] = (s ?? "").split(":");
  return user && household ? { user, household } : null;
};

export const frameName = (s: Simulation) => `${FRAME}${s.user}:${s.household}`;

export const simulationUrl = (s: Simulation) =>
  `/?dev-as=${encodeURIComponent(s.user)}&dev-household=${encodeURIComponent(s.household)}`;

/** Who this window simulates: from its frame name, its address, or what the tab was opened as. */
export function readSimulation(w: {
  name: string;
  framed: boolean;
  search: string;
  tab: Pick<Storage, "getItem" | "setItem">;
}): Simulation | null {
  if (w.framed) return w.name.startsWith(FRAME) ? parse(w.name.slice(FRAME.length)) : null;
  const q = new URLSearchParams(w.search);
  const asked = parse(`${q.get("dev-as") ?? ""}:${q.get("dev-household") ?? ""}`);
  if (asked) {
    w.tab.setItem(MARKER, `${asked.user}:${asked.household}`);
    return asked;
  }
  return parse(w.tab.getItem(MARKER));
}

type Area = Pick<Storage, "getItem" | "setItem" | "removeItem">;

/** The part of `base` that belongs to one simulated member. */
export function scoped(base: Area, s: Simulation): Area {
  const key = (k: string) => `${MARKER}.${s.user}.${k}`;
  return {
    getItem: (k) => base.getItem(key(k)),
    setItem: (k, v) => base.setItem(key(k), v),
    removeItem: (k) => base.removeItem(key(k)),
  };
}

export const simulation: Simulation | null =
  typeof window === "undefined"
    ? null
    : readSimulation({
        name: window.name,
        framed: window.top !== window,
        search: window.location.search,
        tab: window.sessionStorage,
      });

export const simulatedStorage: Area | null = simulation
  ? scoped(window.sessionStorage, simulation)
  : null;

// Out of the address before the router reads it. A frame's address names nobody.
if (simulation && window.location.search.includes("dev-as="))
  window.history.replaceState(null, "", window.location.pathname);
