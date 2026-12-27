import { Link } from "@tanstack/react-router";
import { ArrowUpRight, ScanLine } from "lucide-react";
import type { ReactNode } from "react";
import { tileStyle } from "@/lib/modules";
import { cn } from "@/lib/utils";

/** A card on Today: module tile, title, a link to the module, and its content. */
export function TodayPanel({
  id,
  icon,
  title,
  to,
  primary = false,
  children,
}: {
  id: string;
  icon: ReactNode;
  title: string;
  to: string;
  primary?: boolean;
  children: ReactNode;
}) {
  return (
    <section
      className={cn("panel flex flex-col p-(--panel-pad)", primary && "sm:p-8 xl:row-span-3")}
    >
      <header className={cn("flex items-center gap-3", primary ? "mb-8" : "mb-3")}>
        <span
          className={cn(
            "tile [&_svg]:stroke-[1.75]",
            primary ? "size-12 [&_svg]:size-5" : "size-10 [&_svg]:size-4",
          )}
          style={tileStyle(id)}
        >
          {icon}
        </span>
        <h2 className={cn("flex-1 font-medium", primary ? "text-xl" : "text-base")}>{title}</h2>
        <Link
          to={to}
          aria-label={title}
          className="grid size-(--control-sm) place-items-center rounded-full text-muted-foreground transition hover:bg-accent hover:text-foreground"
        >
          <ArrowUpRight className="size-4" />
        </Link>
      </header>
      {children}
    </section>
  );
}

/** What a Today card says when there is nothing to show, with an optional action. */
export function TodayEmpty({
  text,
  action,
}: {
  text: string;
  action?: { label: string; to: string };
}) {
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-4">
      <p className="max-w-prose text-sm text-muted-foreground">{text}</p>
      {action && (
        <Link
          to={action.to}
          className="inline-flex h-(--control-sm) w-fit items-center gap-2 rounded-full bg-primary px-5 text-sm font-medium text-primary-foreground transition hover:opacity-90"
        >
          <ScanLine className="size-4" /> {action.label}
        </Link>
      )}
    </div>
  );
}
