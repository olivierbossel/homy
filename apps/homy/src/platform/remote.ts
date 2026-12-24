import { connectRemote, type RemoteAdapter, type SessionStore } from "@homy/core";
import { invoke } from "@tauri-apps/api/core";

/** The server's tunnel through the app's Rust side (desktop and mobile); none in a browser. */
export function detectRemote(): RemoteAdapter | undefined {
  if (!("__TAURI_INTERNALS__" in window)) return undefined;
  return {
    open: (ticket) => invoke<string>("remote_open", { ticket }),
    close: () => invoke<void>("remote_close"),
  };
}

/**
 * Choose again between the server's address and its tunnel when the network comes back or the
 * app returns to the foreground (left home, back on the home Wi-Fi). Returns a cleanup.
 */
export function watchNetwork(session: SessionStore, remote: RemoteAdapter | undefined) {
  if (!remote) return () => {};
  const check = () => void connectRemote(session, remote);
  const onVisible = () => {
    if (document.visibilityState === "visible") check();
  };
  window.addEventListener("online", check);
  document.addEventListener("visibilitychange", onVisible);
  return () => {
    window.removeEventListener("online", check);
    document.removeEventListener("visibilitychange", onVisible);
  };
}
