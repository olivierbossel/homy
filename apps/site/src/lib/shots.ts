import type { ImageMetadata } from "astro";

// Captures of the real app, written by scripts/screenshots.mjs: each light, with a dark twin.
const files = import.meta.glob<{ default: ImageMetadata }>("../assets/screenshots/*.webp", {
  eager: true,
});

/** A capture by name. The build stops on one that doesn't exist. */
export function shot(name: string): ImageMetadata {
  const file = files[`../assets/screenshots/${name}.webp`];
  if (!file) throw new Error(`no screenshot named ${name}: run pnpm screenshots ${name}`);
  return file.default;
}
