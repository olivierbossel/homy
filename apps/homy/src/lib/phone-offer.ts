import type { SessionStore } from "@homy/core";
import { create } from "zustand";
import { deviceStorage } from "@/platform/storage";

const KEY = "homy.phone-offer";
type State = "due" | "done" | null;

const store = create<{ state: State }>()(() => ({ state: deviceStorage.getItem(KEY) as State }));
const set = (state: Exclude<State, null>) => {
  deviceStorage.setItem(KEY, state);
  store.setState({ state });
};

/** Phone backup is offered once per phone, after the first sign-in on it. */
export const phoneOffer = {
  /** Follows the session: signing in, not opening the app already signed in. Returns a cleanup. */
  watch: (session: SessionStore) =>
    session.subscribe((now, before) => {
      const signedIn = before.hydrated && !before.token && !!now.token;
      if (signedIn && !store.getState().state) set("due");
    }),
  done: () => set("done"),
};

export const usePhoneOfferDue = () => store((s) => s.state === "due");
