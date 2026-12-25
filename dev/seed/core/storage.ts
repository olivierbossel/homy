// Storage: a "NAS" folder connected as a storage (as an admin does), with old family photos
// and scans imported from it; a WebDAV storage too when `docker compose --profile storage` runs.
import { mkdirSync, writeFileSync } from "node:fs";
import { createConnection } from "node:net";
import { join } from "node:path";
import { photo } from "../apps/photos.ts";
import { DATA_DIR } from "../config.ts";
import type { Seed } from "../context.ts";
import type { Row } from "../lib/api.ts";
import { letterPdf } from "../lib/docs.ts";

const reachable = (port: number) =>
  new Promise<boolean>((resolve) => {
    const s = createConnection({ port, host: "127.0.0.1" });
    s.once("connect", () => {
      s.destroy();
      resolve(true);
    });
    s.once("error", () => resolve(false));
  });

export default async function storage(seed: Seed) {
  const o = seed.users.olivier.api;
  // The files a NAS would already hold: photos from two years ago and scanned papers.
  const nas = join(DATA_DIR, "storages", "nas");
  const old = join(nas, "Photos", "2024 Tessin");
  const scans = join(nas, "Scans");
  mkdirSync(old, { recursive: true });
  mkdirSync(scans, { recursive: true });
  const LOCARNO: [number, number] = [46.1709, 8.7995];
  for (const [file, offset] of [
    ["lake-canal", -560],
    ["summer-forest", -559],
    ["brunch-coffee", -558],
  ] as const) {
    const p = photo({ file, day: offset, time: "15:00", gps: LOCARNO });
    writeFileSync(join(old, p.name), p.bytes);
  }
  writeFileSync(
    join(scans, "Garantie-lave-vaisselle.pdf"),
    letterPdf(
      { name: "Fust SA", lines: ["Buchental 4", "9245 Oberbüren"] },
      "Certificat de garantie",
      ["Lave-vaisselle V-ZUG Adora 60, n° de série 41057 3392", "Garantie: 5 ans dès la livraison"],
    ),
  );
  // Folders to come across when browsing the NAS; nothing in them is imported.
  for (const dir of ["Films", "Musique/Jazz", "Sauvegardes/MacBook", "Vidéos/2019/Été"])
    mkdirSync(join(nas, dir), { recursive: true });

  const loc = await o.post<Row>("/api/storage/locations", {
    name: "NAS du salon",
    settings: { kind: "folder", path: nas },
  });
  await o.post(`/api/storage/locations/${loc.id}/imports`, {
    path: "Photos",
    target: "photos",
  });
  await o.post(`/api/storage/locations/${loc.id}/imports`, {
    path: "Scans",
    target: "documents",
    owner_id: seed.users.olivier.id,
  });
  seed.log(`NAS du salon (${nas}): photos to Family, scans to Olivier`);

  if (await reachable(8081)) {
    await o
      .post("/api/storage/locations", {
        name: "WebDAV (docker)",
        settings: {
          kind: "webdav",
          url: "http://127.0.0.1:8081",
          username: "homy",
          password: "homy",
        },
      })
      .then(() => seed.log("WebDAV (docker) storage"))
      .catch((e: Error) => seed.warn(`WebDAV storage: ${e.message}`));
  } else seed.warn("no WebDAV storage: `docker compose --profile storage up -d` adds one");
}
