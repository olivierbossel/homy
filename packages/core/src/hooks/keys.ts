/** Query keys. Household-scoped keys include the household id so switching refetches. */
export const keys = {
  me: ["me"] as const,
  members: (hid: string | null) => ["households", hid, "members"] as const,
  tokens: (hid: string | null) => ["tokens", hid] as const,
  health: (url: string | null) => ["health", url] as const,
  ai: (hid: string | null) => ["ai", hid] as const,
};
