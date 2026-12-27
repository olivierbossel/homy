import { Outlet } from "@tanstack/react-router";
import { Logo } from "@/components/logo";
import { PageBarSlot } from "@/components/page-bar";
import { AskBar } from "./ask-bar";
import { JobsButton } from "./jobs-indicator";
import { KeyboardShortcuts, MAIN_ID, SkipLink, useFocusOnNavigate } from "./keyboard";
import { Dock, NavPanel, UserMenu } from "./nav";
import { SettingsDrawer } from "./settings-drawer";

export function AppShell() {
  useFocusOnNavigate();
  return (
    <div className="mx-auto flex min-h-dvh max-w-[1600px] gap-(--gutter) p-(--gutter) pt-[max(var(--gutter),env(safe-area-inset-top))] pr-[max(var(--gutter),env(safe-area-inset-right))] pl-[max(var(--gutter),env(safe-area-inset-left))]">
      <SkipLink />
      <NavPanel />
      <div className="min-w-0 flex-1">
        <header className="mb-4 flex items-center justify-between lg:hidden">
          <Logo />
          <div className="flex items-center gap-1">
            <JobsButton />
            <UserMenu compact />
          </div>
        </header>
        <main id={MAIN_ID} tabIndex={-1} className="pb-32">
          <PageBarSlot />
          <Outlet />
        </main>
      </div>
      <AskBar />
      <Dock />
      <SettingsDrawer />
      <KeyboardShortcuts />
    </div>
  );
}
