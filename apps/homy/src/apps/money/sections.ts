/** The parts of Money, each at `/money/<section>`; the overview is `/money`. */
export const MONEY_SECTIONS = [
  "accounts",
  "budget",
  "bills",
  "recurring",
  "goals",
  "shared",
  "taxes",
  "companies",
] as const;
export type MoneySection = (typeof MONEY_SECTIONS)[number];

/**
 * How each part of Money shows several spaces: lists are merged (every account, bill or goal the
 * member sees, with its icon); totals (the overview, the budget) add up the selected spaces; shared
 * expenses and taxes are between members.
 */
export const MONEY_SPACES = {
  overview: "summed",
  accounts: "merged",
  budget: "summed",
  bills: "merged",
  recurring: "merged",
  goals: "merged",
  shared: "none",
  taxes: "none",
  companies: "merged",
} as const satisfies Record<MoneySection | "overview", "merged" | "summed" | "none">;

/** Where each part of Money lives. */
export const moneyPath = (section: MoneySection | "overview") =>
  section === "overview" ? "/money" : `/money/${section}`;

/** The four apps Money replaced, and where their pages went. */
export const OLD_MONEY_PATHS: Record<string, string> = {
  "/invoices": "/money/bills",
  "/subscriptions": "/money/recurring",
  "/budget": "/money/budget",
  "/accounts": "/money/accounts",
};
