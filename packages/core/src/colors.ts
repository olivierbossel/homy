/** The colors spaces, calendars and address books share (as the server stores them) and their
 * hues; the app draws them with the per-theme `--cal-*` lightness and chroma tokens. */
export const COLORS = {
  violet: 295,
  blue: 250,
  teal: 195,
  green: 150,
  amber: 80,
  orange: 50,
  red: 25,
  pink: 350,
} as const;
export type Color = keyof typeof COLORS;
export const COLOR_NAMES = Object.keys(COLORS) as Color[];

/** The color the fewest of `used` have, the first of the palette among equals: what a new calendar
 * or address book starts on. */
export function leastUsedColor(used: string[]): Color {
  const count = (color: Color) => used.filter((u) => u === color).length;
  return COLOR_NAMES.reduce((best, c) => (count(c) < count(best) ? c : best));
}

/** The hue of a color; an unknown one (from a newer server) reads as `fallback`. */
export function hueOf(color: string | null | undefined, fallback: Color = "violet"): number {
  return COLORS[(color ?? fallback) as Color] ?? COLORS[fallback];
}
