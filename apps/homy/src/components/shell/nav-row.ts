/**
 * The shape every row of the sidebar shares (pages, household, spaces, settings, account): bare
 * on the page, a soft fill on hover, icons and labels on the same two vertical lines.
 */
export const navRow =
  "focus-inset flex h-10 shrink-0 items-center gap-3 rounded-[0.75rem] px-3.5 text-left text-[0.9375rem] text-muted-foreground transition-colors duration-200 hover:bg-sidebar-accent/60 hover:text-foreground";

/** For rows that start with a 28px mark (monogram, avatar): it centres on the icons' line. */
export const navMarkRow = "h-12 gap-[7px] pr-3.5 pl-[9px] text-sm text-foreground";
