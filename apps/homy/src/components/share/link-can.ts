import type { AnyLink } from "./store";

type State = Pick<AnyLink, "status">;

/** Links that don't work any more, and stay so unless they are changed. */
export const isOver = (link: State) =>
  ["revoked", "refused", "expired", "gone"].includes(link.status);

/** What the state of a link lets one do with it, in its row and for several at once. */
export const linkCan = (link: State) => ({
  /** It opens: copy it, send it. */
  copy: link.status === "active",
  /** An expired link works again with a later end. */
  change: ["active", "pending", "expired"].includes(link.status),
  stop: !isOver(link),
  forget: isOver(link),
  decide: link.status === "pending",
});
