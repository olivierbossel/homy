import type { AppId } from "@homy/core";
import { Link, useRouterState } from "@tanstack/react-router";
import { Settings2 } from "lucide-react";
import type { ComponentProps } from "react";
import { Button } from "@/components/ui/button";
import { useUserSettings } from "@/lib/user-settings";

/**
 * A link from an app to a section of my settings: it opens in a drawer over the app. In a new tab,
 * or from the settings pages, it opens the section's own page.
 */
export function UserSettingsLink({
  section,
  onClick,
  ...props
}: { section: string } & Omit<ComponentProps<"a">, "href">) {
  const { open } = useUserSettings();
  const onSettingsPage = useRouterState({
    select: (s) => /^\/(settings|household)(\/|$)/.test(s.location.pathname),
  });
  return (
    <Link
      to="/settings/$section"
      params={{ section }}
      aria-haspopup={onSettingsPage ? undefined : "dialog"}
      {...props}
      onClick={(e) => {
        onClick?.(e);
        if (e.defaultPrevented || onSettingsPage) return;
        if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
        e.preventDefault();
        open(section);
      }}
    />
  );
}

/** The gear in an app's header: my own preferences for the app. */
export function AppSettingsLink({ app, label }: { app: AppId; label: string }) {
  return (
    <Button asChild variant="outline" className="size-11 shrink-0 rounded-full">
      <UserSettingsLink section={app} aria-label={label}>
        <Settings2 />
      </UserSettingsLink>
    </Button>
  );
}
