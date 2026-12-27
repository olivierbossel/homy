import { useEffect, useState } from "react";
import { useMedia } from "./media";

/** How long something takes to leave, in ms (`--move-out` in index.css). */
const LEAVE_MS = 200;

/**
 * Keeps something on the page while it moves away: give what it shows, or null once it goes.
 * `value` stays the last one until it has left. Mark the element `inert` and `data-leaving` while
 * `leaving`. With reduced motion it goes at once.
 */
export function useLeaving<T>(value: T | null): { value: T | null; leaving: boolean } {
  const still = useMedia("(prefers-reduced-motion: reduce)");
  const [kept, setKept] = useState(value);
  if (value !== null && value !== kept) setKept(value);
  const leaving = value === null && kept !== null;
  useEffect(() => {
    if (!leaving) return;
    const timer = setTimeout(() => setKept(null), LEAVE_MS);
    return () => clearTimeout(timer);
  }, [leaving]);
  return still ? { value, leaving: false } : { value: value ?? kept, leaving };
}
