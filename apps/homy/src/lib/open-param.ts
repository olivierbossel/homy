import { useNavigate, useRouterState } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { drawerTarget } from "./user-settings";

/** What a link asked a page to open: `?open=<id>` (and `&date=` for the calendar). */
export interface OpenParam {
  id: string;
  date?: string;
}

/**
 * Read `?open` once, then drop it from the URL so closing the item doesn't reopen it.
 * Pages open the item when it is theirs to show. `?open=settings` opens my settings for the app
 * (`settings`, its section) over the page.
 */
export function useOpenParam(path: string, settings?: string): OpenParam | null {
  const navigate = useNavigate();
  const search = useRouterState({
    select: (s) => s.location.search as { open?: string; date?: string },
  });
  // A page still mounted while the router moves to another one must not take its `?open`.
  const here = useRouterState({ select: (s) => s.location.pathname === path });
  const [taken, setTaken] = useState<OpenParam | null>(null);
  useEffect(() => {
    if (!here || !search.open) return;
    if (settings && search.open === "settings") {
      void navigate({ to: path, replace: true, ...drawerTarget(settings, false) });
      return;
    }
    setTaken({ id: search.open, date: search.date });
    void navigate({ to: path, replace: true });
  }, [here, search.open, search.date, navigate, path, settings]);
  return taken;
}
