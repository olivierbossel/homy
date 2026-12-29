// Photos: real pictures (dev/seed/assets/photos, Unsplash licence) given the EXIF a phone writes,
// so they fall on the right days and places: a summer holiday in Valais, a ski weekend, the dog,
// a brunch, a day on the lake, a concert. The years before are in photo-library.ts.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "../config.ts";
import type { Member, Seed } from "../context.ts";
import type { Row } from "../lib/api.ts";
import { atDate } from "../lib/dates.ts";
import { withExif } from "../lib/exif.ts";
import library from "./photo-library.ts";

export const PHOTOS_DIR = join(ROOT, "dev", "seed", "assets", "photos");

const ZERMATT: [number, number] = [46.0207, 7.7491];
const DIABLERETS: [number, number] = [46.3509, 7.1594];
const PULLY: [number, number] = [46.5104, 6.6617];
const LAUSANNE: [number, number] = [46.5197, 6.6323];
const MONTREUX: [number, number] = [46.4312, 6.9107];

interface Shot {
  file: string;
  day: number;
  time: string;
  gps?: [number, number];
}

/** A photo with its EXIF, as the file a phone would upload. */
export function photo(s: Shot, camera?: [string, string]) {
  const bytes = withExif(readFileSync(join(PHOTOS_DIR, `${s.file}.jpg`)), {
    taken: atDate(s.day, s.time),
    gps: s.gps,
    camera,
  });
  return { name: `IMG_${s.file.replace(/\W/g, "_").toUpperCase()}.jpg`, type: "image/jpeg", bytes };
}

async function upload(m: Member, shots: Shot[], space: string, camera?: [string, string]) {
  const ids: string[] = [];
  for (const s of shots) {
    const r = await m.api.upload<Row>("/api/photos", photo(s, camera));
    ids.push(r.id);
  }
  if (space !== "mine" && ids.length)
    for (const id of ids)
      await m.api.post("/api/spaces/share", { kind: "photo", id, space }).catch((e: Error) => {
        throw new Error(`sharing a photo to ${space}: ${e.message}`);
      });
  return ids;
}

export default async function photos(seed: Seed) {
  const { olivier, gisele, sebastien, fanny } = seed.users;
  // Summer holiday in Zermatt, last summer (about five months ago).
  const summer = await upload(
    olivier,
    [
      { file: "summer-lake-view", day: -160, time: "10:12", gps: ZERMATT },
      { file: "summer-ridge", day: -160, time: "11:47", gps: ZERMATT },
      { file: "summer-waterfall", day: -159, time: "14:05", gps: ZERMATT },
      { file: "summer-forest", day: -159, time: "16:30", gps: ZERMATT },
      { file: "summer-hike", day: -158, time: "09:20", gps: ZERMATT },
      { file: "campfire", day: -158, time: "21:40", gps: ZERMATT },
    ],
    "family",
  );
  const album = await olivier.api.post<Row>("/api/albums", {
    name: "Vacances à Zermatt",
    space: "family",
  });
  await olivier.api
    .post(`/api/albums/${album.id}/photos`, { photo_ids: summer })
    .catch((e: Error) => seed.warn(`album photos: ${e.message}`));
  // A link to it for the friends they went with, who may add their own pictures: one waits.
  const link = await olivier.api.post<Row & { token: string }>("/api/files/shares", {
    album_id: album.id,
    label: "Amis de la rando",
    allow_uploads: true,
    strip_location: true,
  });
  await olivier.api
    .upload(
      `/api/s/${link.token}/photos`,
      photo({ file: "summer-hike", day: -158, time: "09:24", gps: ZERMATT }),
      { name: "Marc" },
    )
    .catch((e: Error) => seed.warn(`a visitor's photo: ${e.message}`));

  // Ski weekend two weeks ago.
  await upload(
    gisele,
    [
      { file: "ski-camp", day: -14, time: "11:02", gps: DIABLERETS },
      { file: "ski-village", day: -13, time: "16:45", gps: DIABLERETS },
    ],
    "family",
    ["samsung", "Galaxy S24"],
  );
  // Sunday brunch at home and a day by the lake.
  await upload(
    gisele,
    [
      { file: "brunch-strawberries", day: -6, time: "10:30", gps: PULLY },
      { file: "brunch-raspberries", day: -6, time: "10:31", gps: PULLY },
      { file: "brunch-yogurt", day: -6, time: "10:34", gps: PULLY },
      { file: "brunch-coffee", day: -6, time: "10:52", gps: PULLY },
      { file: "lake-bench", day: -40, time: "17:15", gps: MONTREUX },
      { file: "lake-canal", day: -40, time: "15:02", gps: MONTREUX },
    ],
    "family",
    ["samsung", "Galaxy S24"],
  );
  // A receipt among the photos: found without AI, it waits in Photos → Documents.
  await upload(gisele, [{ file: "receipt", day: -4, time: "12:20", gps: PULLY }], "family", [
    "samsung",
    "Galaxy S24",
  ]);
  // The dog wouldn't sit still: a blurry one, it waits in Photos → Blurry.
  await upload(gisele, [{ file: "dog-moving", day: -5, time: "17:42", gps: PULLY }], "family", [
    "samsung",
    "Galaxy S24",
  ]);
  // Sébastien's concert, his own.
  await upload(
    sebastien,
    [
      { file: "concert", day: -21, time: "22:48", gps: LAUSANNE },
      { file: "lake-street", day: -21, time: "19:30", gps: LAUSANNE },
    ],
    "mine",
    ["Google", "Pixel 8"],
  );
  // Fanny's pictures of the dog: a child's uploads wait for a parent's OK; she shares one to Family.
  const dog = await upload(
    fanny,
    [
      { file: "dog-blanket", day: -3, time: "08:10", gps: PULLY },
      { file: "dog-bed", day: -2, time: "07:55", gps: PULLY },
      { file: "dog-floor", day: -1, time: "18:20", gps: PULLY },
    ],
    "mine",
    ["Apple", "iPhone SE"],
  );
  const first = dog[0];
  if (first)
    await fanny.api
      .post("/api/spaces/share", { kind: "photo", id: first, space: "family" })
      .catch((e: Error) => seed.warn(`Fanny's shared photo: ${e.message}`));
  const past = await library(seed);
  seed.log(`${past.photos} photos of the last four years, ${past.albums} albums of trips`);
  seed.log(
    "21 photos with dates and places, an album with a link and a visitor's photo; Fanny's photos await a parent's OK",
  );
}
