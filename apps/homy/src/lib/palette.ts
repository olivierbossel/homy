import { create } from "zustand";

/** The command palette (⌘P, ⌘K): opened to find something, or from the Ask bar to ask first. */
export const usePalette = create<{
  open: boolean;
  /** Ask Homy comes first. */
  asking: boolean;
  setOpen: (open: boolean, asking?: boolean) => void;
}>((set) => ({
  open: false,
  asking: false,
  setOpen: (open, asking) => set((s) => ({ open, asking: open ? !!asking : s.asking })),
}));

/** The assistant sheet: open, the conversation shown, and a question to send on open. */
export const useAssistant = create<{
  open: boolean;
  conversationId: string | null;
  question: string | null;
  ask: (question?: string) => void;
  show: (conversationId: string | null) => void;
  setOpen: (open: boolean) => void;
  take: () => string | null;
}>((set, get) => ({
  open: false,
  conversationId: null,
  question: null,
  ask: (question) => set({ open: true, question: question?.trim() || null }),
  show: (conversationId) => set({ conversationId }),
  setOpen: (open) => set({ open }),
  take: () => {
    const q = get().question;
    set({ question: null });
    return q;
  },
}));
