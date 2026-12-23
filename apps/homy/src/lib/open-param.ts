import { useNavigate, useRouterState } from "@tanstack/react-router";
import { useEffect, useState } from "react";

/** What a link asked a page to open: `?open=<id>` (and `&date=` for the calendar). */
export interface OpenParam {
  id: string;
  date?: string;
}

/**
 * Read `?open` once, then drop it from the URL so closing the item doesn't reopen it.
 * Pages open the item when it is theirs to show.
 */
export function useOpenParam(path: string): OpenParam | null {
  const navigate = useNavigate();
  const search = useRouterState({
    select: (s) => s.location.search as { open?: string; date?: string },
  });
  // A page still mounted while the router moves to another one must not take its `?open`.
  const here = useRouterState({ select: (s) => s.location.pathname === path });
  const [taken, setTaken] = useState<OpenParam | null>(null);
  useEffect(() => {
    if (!here || !search.open) return;
    setTaken({ id: search.open, date: search.date });
    void navigate({ to: path, replace: true });
  }, [here, search.open, search.date, navigate, path]);
  return taken;
}
