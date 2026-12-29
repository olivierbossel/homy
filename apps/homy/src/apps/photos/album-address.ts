import { useNavigate, useRouterState } from "@tanstack/react-router";
import { useCallback, useEffect, useRef } from "react";

/**
 * The open album, kept in the address (`/photos?album=<id>`): reloading, going back and a bookmark
 * all lead to it. `onArrive` runs when the address changes by itself (back, forward, a link).
 */
export function useAlbumAddress(onArrive: () => void) {
  const navigate = useNavigate();
  const search = useRouterState({
    select: (s) =>
      s.location.pathname === "/photos" ? (s.location.search as Record<string, unknown>) : null,
  });
  const current = useRef<string | undefined>(undefined);
  if (search) {
    if (typeof search.album === "string") current.current = search.album;
    // `?open=` asks for something over the page, which stays where it is.
    else if (search.open == null) current.current = undefined;
  }
  const albumId = current.current;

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
      void navigate({ to: "/photos", search: { album: id }, replace });
    },
    [navigate],
  );
  return { albumId, setAlbumId, address: () => ({ album: current.current }) };
}
