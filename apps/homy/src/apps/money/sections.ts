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
