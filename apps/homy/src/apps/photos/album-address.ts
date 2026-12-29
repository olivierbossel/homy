import { useNavigate, useRouterState } from "@tanstack/react-router";
import { useCallback, useEffect, useRef } from "react";

const addressOf = (id: string | undefined) => (id ? `/photos/${id}` : "/photos");

/**
 * The open album, kept in the address (`/photos/<id>`; links may say `/photos?album=<id>`): reloading,
 * going back and a bookmark all lead to it. `onArrive` runs when the address changes by itself
 * (back, forward, a link).
 */
export function useAlbumAddress(onArrive: () => void) {
  const navigate = useNavigate();
  const { pathname, search } = useRouterState({ select: (s) => s.location });
  const { album, open } = search as { album?: unknown; open?: unknown };
  const current = useRef<string | undefined>(undefined);
  const [, app, inPath] = pathname.split("/");
  const asked = !inPath && typeof album === "string" ? album : undefined;
  // The router may already be on its way to another page.
  if (app === "photos") {
    if (inPath || asked) current.current = inPath || asked;
    // `?open=` asks for something over the page, which stays where it is.
    else if (open == null) current.current = undefined;
  }
  const albumId = current.current;

  // `?open=` moves to the album's address by itself.
  const move = app === "photos" && open == null ? asked : undefined;
  useEffect(() => {
    if (move) void navigate({ to: addressOf(move), replace: true });
  }, [move, navigate]);

  const chosen = useRef(albumId);
  const arrive = useRef(onArrive);
  arrive.current = onArrive;
  useEffect(() => {
    if (chosen.current !== albumId) arrive.current();
    chosen.current = albumId;
  }, [albumId]);

  const setAlbumId = useCallback(
    (id: string | undefined, { replace = false } = {}) => {
      if (id === current.current) return;
      chosen.current = id;
      void navigate({ to: addressOf(id), replace });
    },
    [navigate],
  );
  return { albumId, setAlbumId, address: () => addressOf(current.current) };
}
