import { Outlet } from "@tanstack/react-router";
import { Logo } from "@/components/logo";
import { AskBar } from "./ask-bar";
import { Dock, NavPanel, UserMenu } from "./nav";

export function AppShell() {
  return (
    <div className="mx-auto flex min-h-dvh max-w-[1600px] gap-4 p-4">
      <NavPanel />
      <div className="min-w-0 flex-1">
        <header className="mb-4 flex items-center justify-between lg:hidden">
          <Logo />
          <UserMenu compact />
        </header>
        <main className="pb-28">
          <Outlet />
        </main>
      </div>
      <AskBar />
      <Dock />
    </div>
  );
}
