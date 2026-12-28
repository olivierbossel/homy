/** GitHub Sponsors' checkout for an amount in whole dollars, or null when the amount isn't one. */
export function checkout(base: string, frequency: string, amount: string): string | null {
  const n = amount.trim();
  if (!/^\d{1,5}$/.test(n) || Number(n) < 1) return null;
  const url = new URL(base);
  url.searchParams.set("frequency", frequency === "recurring" ? "recurring" : "one-time");
  url.searchParams.set("amount", String(Number(n)));
  return url.href;
}
