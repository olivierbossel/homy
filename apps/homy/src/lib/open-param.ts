import { useNavigate, useRouterState } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import { drawerTarget } from "./user-settings";

/** What a link asked a page to open: `?open=<id>` (and `&date=` for the calendar). */
export interface OpenParam {
  id: string;
  date?: string;
}

/**
 * Read `?open` once, then drop it from the URL so closing the item doesn't reopen it.
 * Pages open the item when it is theirs to show. `?open=settings` opens my settings for the app
 * (`settings`, its section) over the page. `verbs` are words that do something instead of naming an
 * item (`?open=new`): they run, and are never returned as an id. `fields` take other parameters,
 * such as words to search (`?q=`). `rest` is what the address keeps, such as the open album.
 */
export function useOpenParam(
  path: string,
  settings?: string,
  verbs?: Record<string, () => void>,
  fields?: Record<string, (value: string) => void>,
  rest?: () => Record<string, string | undefined>,
): OpenParam | null {
  const navigate = useNavigate();
  const search = useRouterState({
    select: (s) => s.location.search as Record<string, unknown>,
  });
  // A page still mounted while the router moves to another one must not take its `?open`.
  // Nor one the router is still moving to: the parts of Money first show in the page being left,
  // which then goes away with what it opened.
  const here = useRouterState({
    select: (s) => s.location.pathname === path && s.resolvedLocation?.pathname === path,
  });
  const asked = useRef({ verbs, fields, rest });
  asked.current = { verbs, fields, rest };
  const [taken, setTaken] = useState<OpenParam | null>(null);
  // As text: words that look like a number or a JSON value are read as one.
  const text = (key: string) => (search[key] == null ? "" : String(search[key]));
  const open = text("open");
  const date = text("date") || undefined;
  const given = Object.keys(fields ?? {})
    .filter((k) => text(k))
    .map((k) => [k, text(k)] as const);
  const key = JSON.stringify([open, date, given]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` stands for what is asked
  useEffect(() => {
    if (!here || (!open && given.length === 0)) return;
    const search = asked.current.rest?.() ?? {};
    if (settings && open === "settings") {
      void navigate({ to: path, search, replace: true, ...drawerTarget(settings, false) });
      return;
    }
    for (const [k, value] of given) asked.current.fields?.[k]?.(value);
    const verb = asked.current.verbs?.[open];
    if (verb) verb();
    else if (open) setTaken({ id: open, date });
    void navigate({ to: path, search, replace: true });
  }, [here, key, navigate, path, settings]);
  return taken;
}
