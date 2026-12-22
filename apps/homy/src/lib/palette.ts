import { create } from "zustand";

/** Open state of the ⌘K / Ask Homy palette, shared by the ask bar and the mobile dock. */
export const usePalette = create<{ open: boolean; setOpen: (open: boolean) => void }>((set) => ({
  open: false,
  setOpen: (open) => set({ open }),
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
