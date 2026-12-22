import { create } from "zustand";

/** Open state of the ⌘K / Ask Homy palette, shared by the ask bar and the mobile dock. */
export const usePalette = create<{ open: boolean; setOpen: (open: boolean) => void }>((set) => ({
  open: false,
  setOpen: (open) => set({ open }),
}));
