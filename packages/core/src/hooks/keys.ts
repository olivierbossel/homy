/** Query keys. Household-scoped keys include the household id so switching refetches. */
export const keys = {
  me: ["me"] as const,
  instance: (part: "settings" | "households" | "users" | "models" | "about" | "remote") =>
    ["instance", part] as const,
  members: (hid: string | null) => ["households", hid, "members"] as const,
  tokens: (hid: string | null) => ["tokens", hid] as const,
  health: (url: string | null) => ["health", url] as const,
  ai: (hid: string | null) => ["ai", hid] as const,
  policy: (hid: string | null, userId: string) => ["households", hid, "policy", userId] as const,
  usage: (hid: string | null, userId: string) => ["households", hid, "usage", userId] as const,
  quotas: (hid: string | null) => ["households", hid, "quotas"] as const,
  storage: (hid: string | null) => ["households", hid, "storage"] as const,
  storages: (hid: string | null) => ["households", hid, "storages"] as const,
  storageImports: (hid: string | null) => ["households", hid, "storage-imports"] as const,
  files: (hid: string | null, path: string) => ["households", hid, "files", path] as const,
  approvals: (hid: string | null) => ["households", hid, "approvals"] as const,
  spaces: (hid: string | null) => ["households", hid, "spaces"] as const,
  formerSpaces: (hid: string | null) => ["households", hid, "former-spaces"] as const,
  spaceView: (hid: string | null) => ["households", hid, "space-view"] as const,
  exports: (hid: string | null) => ["households", hid, "exports"] as const,
  imports: (hid: string | null) => ["households", hid, "imports"] as const,
};
