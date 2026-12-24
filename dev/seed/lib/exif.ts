// Adds EXIF (when and where a photo was taken, which camera) to a JPEG, so the seeded photos
// land on the right day and place like photos from a phone.

export interface PhotoMeta {
  taken: Date;
  /** Latitude, longitude in degrees. */
  gps?: [number, number];
  camera?: [make: string, model: string];
}

type Entry = { tag: number; type: number; count: number; data: Buffer };

const ASCII = 2;
const SHORT = 3;
const LONG = 4;
const RATIONAL = 5;

const ascii = (tag: number, s: string): Entry => {
  const data = Buffer.from(`${s}\0`, "latin1");
  return { tag, type: ASCII, count: data.length, data };
};
const rationals = (tag: number, values: [number, number][]): Entry => {
  const data = Buffer.alloc(values.length * 8);
  values.forEach(([n, d], i) => {
    data.writeUInt32BE(n, i * 8);
    data.writeUInt32BE(d, i * 8 + 4);
  });
  return { tag, type: RATIONAL, count: values.length, data };
};
const long = (tag: number, v: number): Entry => {
  const data = Buffer.alloc(4);
  data.writeUInt32BE(v);
  return { tag, type: LONG, count: 1, data };
};
const short = (tag: number, v: number): Entry => {
  const data = Buffer.alloc(4);
  data.writeUInt16BE(v);
  return { tag, type: SHORT, count: 1, data };
};

/** One IFD at `offset` (from the TIFF header); returns its bytes, the data after it included. */
function ifd(entries: Entry[], offset: number): Buffer {
  entries.sort((a, b) => a.tag - b.tag);
  const size = 2 + entries.length * 12 + 4;
  let dataOffset = offset + size;
  const head = Buffer.alloc(size);
  const extra: Buffer[] = [];
  head.writeUInt16BE(entries.length, 0);
  entries.forEach((e, i) => {
    const at = 2 + i * 12;
    head.writeUInt16BE(e.tag, at);
    head.writeUInt16BE(e.type, at + 2);
    head.writeUInt32BE(e.count, at + 4);
    if (e.data.length <= 4) e.data.copy(head, at + 8);
    else {
      head.writeUInt32BE(dataOffset, at + 8);
      const padded = e.data.length % 2 ? Buffer.concat([e.data, Buffer.alloc(1)]) : e.data;
      extra.push(padded);
      dataOffset += padded.length;
    }
  });
  return Buffer.concat([head, ...extra]);
}

/** `YYYY:MM:DD HH:MM:SS` in the photo's local time (Zurich). */
function exifDate(d: Date): string {
  const p = new Intl.DateTimeFormat("en-CA", {
    timeZone: "Europe/Zurich",
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
    hourCycle: "h23",
  }).formatToParts(d);
  const g = (t: string) => p.find((x) => x.type === t)?.value ?? "00";
  return `${g("year")}:${g("month")}:${g("day")} ${g("hour")}:${g("minute")}:${g("second")}`;
}

const dms = (deg: number): [number, number][] => {
  const a = Math.abs(deg);
  const d = Math.floor(a);
  const m = Math.floor((a - d) * 60);
  const s = Math.round(((a - d) * 60 - m) * 60 * 100);
  return [
    [d, 1],
    [m, 1],
    [s, 100],
  ];
};

function offsetOf(d: Date): string {
  const name =
    new Intl.DateTimeFormat("en", { timeZone: "Europe/Zurich", timeZoneName: "longOffset" })
      .formatToParts(d)
      .find((x) => x.type === "timeZoneName")?.value ?? "GMT";
  return name === "GMT" ? "+00:00" : name.slice(3);
}

/** The JPEG with an APP1 Exif segment carrying `meta` (any existing APP1 is kept after it). */
export function withExif(jpeg: Buffer, meta: PhotoMeta): Buffer {
  if (jpeg[0] !== 0xff || jpeg[1] !== 0xd8) throw new Error("not a JPEG");
  const when = exifDate(meta.taken);
  const [make, model] = meta.camera ?? ["Apple", "iPhone 15"];
  // Layout: TIFF header (8) | IFD0 | Exif IFD | GPS IFD, offsets from the TIFF header.
  const ifd0Entries = (exifAt: number, gpsAt?: number): Entry[] => [
    ascii(0x010f, make),
    ascii(0x0110, model),
    short(0x0112, 1),
    ascii(0x0132, when),
    long(0x8769, exifAt),
    ...(gpsAt !== undefined ? [long(0x8825, gpsAt)] : []),
  ];
  // Sizes don't depend on the offset values, so build once to measure, then for real.
  const probe = ifd(ifd0Entries(0, meta.gps ? 0 : undefined), 8);
  const exifAt = 8 + probe.length;
  const exifEntries = [
    ascii(0x9003, when),
    ascii(0x9004, when),
    ascii(0x9011, offsetOf(meta.taken)),
  ];
  const exifIfd = ifd(exifEntries, exifAt);
  const gpsAt = meta.gps ? exifAt + exifIfd.length : undefined;
  const ifd0 = ifd(ifd0Entries(exifAt, gpsAt), 8);
  const parts = [ifd0, exifIfd];
  if (meta.gps && gpsAt !== undefined) {
    const [lat, lon] = meta.gps;
    parts.push(
      ifd(
        [
          { tag: 0x0000, type: 1, count: 4, data: Buffer.from([2, 3, 0, 0]) },
          ascii(0x0001, lat >= 0 ? "N" : "S"),
          rationals(0x0002, dms(lat)),
          ascii(0x0003, lon >= 0 ? "E" : "W"),
          rationals(0x0004, dms(lon)),
        ],
        gpsAt,
      ),
    );
  }
  const tiff = Buffer.concat([Buffer.from([0x4d, 0x4d, 0x00, 0x2a, 0, 0, 0, 8]), ...parts]);
  const payload = Buffer.concat([Buffer.from("Exif\0\0", "latin1"), tiff]);
  const seg = Buffer.alloc(4);
  seg.writeUInt16BE(0xffe1, 0);
  seg.writeUInt16BE(payload.length + 2, 2);
  return Buffer.concat([jpeg.subarray(0, 2), seg, payload, jpeg.subarray(2)]);
}
