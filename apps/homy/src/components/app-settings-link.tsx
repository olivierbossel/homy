import type { AppId } from "@homy/core";
import { Link, Navigate } from "@tanstack/react-router";
import { Settings2 } from "lucide-react";
import { Button } from "@/components/ui/button";

/**
 * The gear in an app's header: my own preferences for the app, in Settings. A link to the
 * app with `?open=settings` (`redirect`) goes there too.
 */
export function AppSettingsLink({
  app,
  label,
  redirect = false,
}: {
  app: AppId;
  label: string;
  redirect?: boolean;
}) {
  if (redirect) return <Navigate to="/settings/$section" params={{ section: app }} replace />;
  return (
    <Button asChild variant="outline" className="size-11 shrink-0 rounded-full">
      <Link to="/settings/$section" params={{ section: app }} aria-label={label}>
        <Settings2 />
      </Link>
    </Button>
  );
}
