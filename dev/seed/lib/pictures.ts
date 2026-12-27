// Pictures for the bulk of the photo library: real photos from Lorem Picsum (Unsplash licence),
// downloaded at the first seed and kept in `dev/.cache/photos`, so git doesn't carry 30 MB of them.
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../config.ts";

const CACHE = join(ROOT, "dev", ".cache", "photos");

/** Runs `work` on every item, `width` at a time; the results keep the order of `items`. */
export async function each<T, R>(items: T[], width: number, work: (item: T) => Promise<R>) {
  const out: R[] = new Array(items.length);
  let next = 0;
  const worker = async () => {
    while (next < items.length) {
      const i = next++;
      out[i] = await work(items[i] as T);
    }
  };
  await Promise.all(Array.from({ length: width }, worker));
  return out;
}

/** The JPEG of Picsum photo `id`, or null when it isn't kept yet and can't be downloaded. */
async function picture(id: number): Promise<Buffer | null> {
  const file = join(CACHE, `${id}.jpg`);
  if (existsSync(file)) return readFileSync(file);
  // Like on a phone, some are upright.
  const size = id % 4 === 0 ? "768/1024" : "1024/768";
  try {
    const r = await fetch(`https://picsum.photos/id/${id}/${size}`, {
      signal: AbortSignal.timeout(20_000),
    });
    const bytes = Buffer.from(await r.arrayBuffer());
    if (!r.ok || bytes[0] !== 0xff || bytes[1] !== 0xd8) return null;
    // Whole or not at all: a seed stopped halfway leaves no cut picture behind.
    writeFileSync(`${file}.part`, bytes);
    renameSync(`${file}.part`, file);
    return bytes;
  } catch {
    return null;
  }
}

/** The pictures that could be had, by id. Without a network, those of an earlier seed. */
export async function pictures(ids: number[]): Promise<Map<number, Buffer>> {
  mkdirSync(CACHE, { recursive: true });
  const got = new Map<number, Buffer>();
  const add = async (id: number) => {
    const bytes = await picture(id);
    if (bytes) got.set(id, bytes);
  };
  // One first: offline, that says it without trying hundreds.
  const missing = ids.filter((id) => !existsSync(join(CACHE, `${id}.jpg`)));
  const probe = missing[0];
  if (probe !== undefined) await add(probe);
  const offline = probe !== undefined && !got.has(probe);
  const rest = ids.filter((id) => !got.has(id));
  await each(offline ? rest.filter((id) => !missing.includes(id)) : rest, 10, add);
  return got;
}
