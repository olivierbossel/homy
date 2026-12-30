import { type KeyboardEvent, useEffect, useRef } from "react";
import { busy } from "@/components/shell/keyboard";

export interface Modifiers {
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
}

/**
 * What a click on an item does where several can be selected: Cmd/Ctrl + click starts selecting
 * with this item; while selecting, a click picks or drops one and Shift + click adds everything
 * from the last one picked. `null`: a normal click, which opens the item.
 */
export function pickMode(e: Modifiers, selecting: boolean): "toggle" | "extend" | null {
  if (selecting && e.shiftKey) return "extend";
  if (selecting || e.metaKey || e.ctrlKey) return "toggle";
  return null;
}

const withModifier = (e: KeyboardEvent) =>
  (e.key === "Enter" || e.key === " ") && !e.altKey && (e.metaKey || e.ctrlKey || e.shiftKey);

/**
 * The same with the keyboard, for a button: Enter or Space with Cmd, Ctrl or Shift. Browsers don't
 * agree on whether these click, so the click of their own is prevented.
 */
export function pickKeys(act: (e: KeyboardEvent) => void) {
  return {
    onKeyDown: (e: KeyboardEvent) => {
      if (!withModifier(e)) return;
      e.preventDefault();
      if (!e.repeat) act(e);
    },
    onKeyUp: (e: KeyboardEvent) => {
      if (e.key === " " && withModifier(e)) e.preventDefault();
    },
  };
}

/** Esc stops selecting, unless a field, a dialog or a menu takes the key. */
export function useEscapeSelecting(selecting: boolean, stop: () => void) {
  const latest = useRef(stop);
  latest.current = stop;
  useEffect(() => {
    if (!selecting) return;
    const on = (e: globalThis.KeyboardEvent) => {
      if (e.key === "Escape" && !busy(e)) latest.current();
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
  }, [selecting]);
}
