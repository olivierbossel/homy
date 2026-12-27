/**
 * The shape every row of the sidebar shares (pages, household, spaces, settings, account): bare
 * on the page, a soft fill on hover, icons and labels on the same two vertical lines.
 */
export const navRow =
  "focus-inset flex h-(--nav-row) shrink-0 items-center gap-3 rounded-[0.875rem] px-4 text-left text-sm text-muted-foreground transition-colors duration-200 hover:bg-sidebar-accent/60 hover:text-foreground";

/** For rows that start with a 36px mark (monogram, avatar): it centres on the icons' line. */
export const navMarkRow = "h-14 gap-2 pr-4 pl-[7px] text-sm text-foreground";
