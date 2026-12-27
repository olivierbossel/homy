import { useNavigate, useRouter, useRouterState } from "@tanstack/react-router";
import { useCallback } from "react";

/**
 * The section of my settings open in the drawer over the current page. It lives in the history
 * entry: Back closes the drawer, and the address shows (and copies) the section's own page.
 */
declare module "@tanstack/react-router" {
  interface HistoryState {
    settings?: string;
    /** The drawer has its own history entry, which closing it leaves. */
    settingsPushed?: boolean;
  }
}

/** Where a navigation that opens the drawer goes: the same page, under the section's address. */
export const drawerTarget = (section: string, pushed: boolean) => ({
  state: { settings: section, settingsPushed: pushed },
  mask: { to: "/settings/$section", params: { section } } as const,
  resetScroll: false,
});

/** The section shown in the drawer, how to open one, and how to close it. */
export function useUserSettings() {
  const router = useRouter();
  const navigate = useNavigate();
  const section = useRouterState({ select: (s) => s.location.state.settings });
  const open = useCallback(
    (next: string) => {
      const { settings, settingsPushed } = router.state.location.state;
      // From the drawer itself, the new section takes the place of the open one.
      const replace = settings !== undefined;
      void navigate({
        to: ".",
        search: true,
        hash: true,
        replace,
        ...drawerTarget(next, replace ? !!settingsPushed : true),
      });
    },
    [router, navigate],
  );
  const close = useCallback(() => {
    const { settings, settingsPushed } = router.state.location.state;
    if (settings === undefined) return;
    if (settingsPushed) router.history.back();
    else void navigate({ to: ".", search: true, hash: true, replace: true, resetScroll: false });
  }, [router, navigate]);
  return { section, open, close };
}
