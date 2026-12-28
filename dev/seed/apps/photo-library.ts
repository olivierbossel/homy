// The years of photos behind the recent ones: trips and weekends over four years, enough for the
// timeline, "Go to date", events and places to have something to show. Every picture is a
// different one, so they don't end up in Photos → Duplicates.
import type { Member, Seed } from "../context.ts";
import type { Row } from "../lib/api.ts";
import { atDate } from "../lib/dates.ts";
import { withExif } from "../lib/exif.ts";
import { each, pictures } from "../lib/pictures.ts";
import type { UserKey } from "../users.ts";

type Place = [number, number];

interface Outing {
  /** Days from the seed day. */
  day: number;
  at: Place;
  by: Exclude<UserKey, "fanny">;
  /** In the member's own Space when not set. */
  family?: true;
  /** A Family album of them. */
  album?: string;
  /** Picsum ids, in the order they were taken. */
  shots: number[];
}

/** Photos taken in a day before the next day starts. */
const A_DAY = 8;

const HOME: Place = [46.5104, 6.6617];

// biome-ignore format: a table reads better than a page per outing
export const OUTINGS: Outing[] = [
  // Trips
  { day: -1420, at: [48.8584, 2.2945], by: "olivier", family: true, album: "Paris", shots: [318, 234, 420, 358, 410, 396, 363, 290, 389, 240] },
  { day: -1290, at: [40.7061, -73.9969], by: "olivier", family: true, album: "New York", shots: [364, 57, 43, 84, 238, 249, 259, 274, 299, 354, 376, 411, 430, 439, 441, 500, 520, 522, 221, 214, 283, 88, 321] },
  { day: -1100, at: [36.4618, 25.3753], by: "gisele", family: true, album: "Grèce", shots: [49, 211, 124, 501, 77, 162, 271, 130] },
  { day: -1010, at: [31.0802, -4.0133], by: "olivier", shots: [525, 261, 196, 184, 185, 247, 141] },
  { day: -930, at: [37.8199, -122.4783], by: "olivier", family: true, album: "Californie", shots: [392, 436, 503, 74, 134, 496, 417, 448, 108, 281, 372, 427, 215, 154, 155, 440, 350, 516, 362, 317, 144, 132, 314, 179] },
  { day: -800, at: [51.5081, -0.0759], by: "sebastien", shots: [122, 193, 405, 270, 485, 347, 268, 269, 199, 168] },
  { day: -720, at: [13.7563, 100.5018], by: "gisele", shots: [45, 218, 382, 371, 342, 460, 523, 391] },
  { day: -575, at: [64.1466, -21.9426], by: "olivier", family: true, album: "Islande", shots: [514, 513, 508, 506, 509, 510, 511, 512, 515, 393, 379, 474, 475, 455, 458, 461, 465, 236] },
  { day: -430, at: [44.1461, 9.6439], by: "gisele", family: true, album: "Italie", shots: [397, 322, 369, 398, 308, 257, 118, 116, 323, 75, 374, 78] },
  { day: -330, at: [38.7223, -9.1393], by: "gisele", shots: [419, 402, 409, 131, 100, 404, 37, 101] },
  { day: -245, at: [60.9068, 7.1883], by: "olivier", family: true, album: "Norvège", shots: [507, 519, 482, 450, 477, 472, 473, 447, 443, 381, 11] },
  { day: -95, at: [59.3293, 18.0686], by: "olivier", family: true, album: "Stockholm", shots: [288, 50, 273, 194, 264, 280] },
  // In the mountains
  { day: -1385, at: [46.0207, 7.7491], by: "olivier", family: true, shots: [327, 377, 256, 260, 328, 423] },
  { day: -1240, at: [46.5593, 7.8926], by: "olivier", family: true, shots: [231, 287, 416, 484, 434] },
  { day: -880, at: [46.2333, 7.3667], by: "olivier", shots: [235, 296, 29, 243, 191] },
  { day: -655, at: [46.8003, 9.8293], by: "gisele", family: true, shots: [368, 406, 432, 251, 278] },
  { day: -500, at: [46.3509, 7.1594], by: "olivier", family: true, shots: [294, 272, 54, 386, 66] },
  // Walks in the woods and the fields
  { day: -1355, at: [46.5628, 6.7019], by: "gisele", shots: [10, 17, 28, 81, 83, 15] },
  { day: -1180, at: [46.6, 6.55], by: "gisele", family: true, shots: [161, 167, 301, 309, 330, 388] },
  { day: -1055, at: [46.62, 6.72], by: "olivier", shots: [227, 229, 254, 324, 335, 190] },
  { day: -855, at: [46.55, 6.8], by: "gisele", family: true, shots: [107, 110, 112, 109, 165, 85] },
  { day: -760, at: [46.58, 6.61], by: "olivier", shots: [339, 340, 353, 466, 471, 476] },
  { day: -690, at: [46.68, 6.63], by: "olivier", family: true, shots: [170, 173, 174, 187, 206, 228] },
  { day: -470, at: [46.6, 6.7], by: "gisele", shots: [478, 498, 502, 518, 127, 136, 216] },
  { day: -385, at: [46.63, 6.58], by: "olivier", family: true, shots: [277, 337, 387, 468, 480, 492] },
  { day: -290, at: [46.57, 6.68], by: "olivier", shots: [197, 204, 69, 33, 98, 459] },
  { day: -205, at: [46.61, 6.64], by: "gisele", family: true, shots: [62, 71, 93, 94, 487, 103] },
  { day: -120, at: [46.59, 6.75], by: "olivier", family: true, shots: [255, 59, 200, 169, 65, 401] },
  { day: -62, at: [46.6, 6.69], by: "olivier", family: true, shots: [413, 95, 70, 253, 186] },
  // By the lake
  { day: -1140, at: [46.4312, 6.9107], by: "olivier", family: true, shots: [128, 230, 293, 87, 203] },
  { day: -970, at: [46.4628, 6.8419], by: "gisele", shots: [384, 385, 135, 147, 217] },
  { day: -610, at: [46.5065, 6.6256], by: "olivier", family: true, shots: [469, 481, 172, 390, 412] },
  { day: -180, at: [46.3833, 6.2396], by: "olivier", family: true, shots: [16, 13, 12, 14, 275, 316] },
  // The garden and home
  { day: -1330, at: HOME, by: "gisele", shots: [106, 152, 82, 360, 306] },
  { day: -1210, at: HOME, by: "olivier", shots: [250, 145, 39, 403, 319] },
  { day: -1080, at: HOME, by: "gisele", family: true, shots: [30, 63, 225, 292, 312] },
  { day: -905, at: HOME, by: "gisele", shots: [189, 159, 239, 25, 55, 400] },
  { day: -745, at: HOME, by: "olivier", shots: [111, 133, 183, 146, 76] },
  { day: -540, at: HOME, by: "gisele", family: true, shots: [326, 365, 42, 425, 488, 102] },
  { day: -355, at: HOME, by: "gisele", family: true, shots: [407, 56, 223, 232, 171] },
  { day: -265, at: HOME, by: "olivier", shots: [40, 248, 367, 24, 157] },
  { day: -150, at: HOME, by: "gisele", shots: [19, 18, 41, 35, 517] },
  // Town
  { day: -830, at: [46.5197, 6.6323], by: "sebastien", shots: [158, 117, 453, 351, 195, 395] },
  { day: -410, at: [47.3769, 8.5417], by: "olivier", shots: [242, 220, 352, 345, 348, 524] },
  { day: -75, at: [46.2044, 6.1432], by: "gisele", family: true, shots: [163, 212, 336, 289, 192] },
];

const CAMERA: Partial<Record<UserKey, [string, string]>> = {
  gisele: ["samsung", "Galaxy S24"],
  sebastien: ["Google", "Pixel 8"],
};

const pad = (n: number) => String(n).padStart(2, "0");

/** When and where each photo of an outing was taken: some a day, less than an hour apart. */
function shotsOf(o: Outing) {
  return o.shots.map((id, i) => {
    const minutes = 9 * 60 + 20 + (i % A_DAY) * 52 + (id % 37);
    return {
      id,
      outing: o,
      taken: atDate(
        o.day + Math.floor(i / A_DAY),
        `${pad(Math.floor(minutes / 60))}:${pad(minutes % 60)}`,
      ),
      gps: [o.at[0] + ((id % 9) - 4) / 2000, o.at[1] + ((id % 7) - 3) / 2000] as Place,
    };
  });
}

/**
 * Uploads the library as its members; returns how many photos and albums it added. `albumName` gives
 * the albums other names (dev/demo is in English).
 */
export default async function library(
  seed: { users: Record<Outing["by"], Pick<Member, "api">>; warn: Seed["warn"] },
  albumName: (name: string) => string = (name) => name,
) {
  const shots = OUTINGS.flatMap(shotsOf);
  const got = await pictures(shots.map((s) => s.id));
  if (got.size < shots.length)
    seed.warn(
      `${shots.length - got.size} of ${shots.length} library photos couldn't be downloaded from picsum.photos; the next seed tries again.`,
    );
  const ids = new Map<number, string>();
  await each(shots, 6, async ({ id, outing, taken, gps }) => {
    const picture = got.get(id);
    if (!picture) return;
    const bytes = withExif(picture, { taken, gps, camera: CAMERA[outing.by] });
    const file = { name: `IMG_${pad(id).padStart(4, "0")}.jpg`, type: "image/jpeg", bytes };
    const space = outing.family ? "family" : "mine";
    const r = await seed.users[outing.by].api.upload<Row>("/api/photos", file, { space });
    ids.set(id, r.id);
  });
  let albums = 0;
  for (const o of OUTINGS) {
    const photo_ids = o.shots.flatMap((id) => ids.get(id) ?? []);
    if (!o.album || !photo_ids.length) continue;
    const { api } = seed.users[o.by];
    const album = await api.post<Row>("/api/albums", {
      name: albumName(o.album),
      space: "family",
    });
    await api.post(`/api/albums/${album.id}/photos`, { photo_ids });
    albums++;
  }
  return { photos: ids.size, albums };
}
