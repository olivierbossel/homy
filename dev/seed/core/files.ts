// The Files area: plain folders and files of any type, next to Photos and Documents.
import type { Seed } from "../context.ts";
import { letterPdf } from "../lib/docs.ts";

const csv = [
  "Pièce;Largeur (cm);Hauteur (cm)",
  "Salon;420;250",
  "Cuisine;310;250",
  "Chambre Fanny;290;245",
].join("\n");

export default async function files(seed: Seed) {
  const { olivier } = seed.users;
  const folder = (parent: string, name: string) =>
    olivier.api.post("/api/files/folders", { parent, name });
  const put = (path: string, relative: string, type: string, bytes: Uint8Array | string) =>
    olivier.api.upload(
      "/api/files/upload",
      { name: relative.split("/").at(-1) ?? relative, type, bytes },
      {
        path,
        relative,
      },
    );
  await folder("shared/Files", "Maison");
  await put("shared/Files/Maison", "Travaux/mesures.csv", "text/csv", csv);
  await put(
    "shared/Files/Maison",
    "Travaux/devis-peinture.pdf",
    "application/pdf",
    letterPdf({ name: "Peinture Rochat SA", lines: ["Rue du Lac 4", "1009 Pully"] }, "Devis", [
      "Peinture salon et cuisine: CHF 3'850.-",
    ]),
  );
  await put(
    "shared/Files/Maison",
    "codes-wifi.txt",
    "text/plain",
    "Réseau: Bossel\nInvités: Bossel-Invites",
  );
  await folder("shared/Files", "Vacances");
  await put(
    "shared/Files/Vacances",
    "liste-valise.md",
    "text/markdown",
    "# Valise\n- Passeports\n- Chargeurs\n",
  );
  // Olivier keeps the house folder at hand, and shares the packing list with a link.
  await olivier.api.post("/api/files/favorites", { path: "shared/Files/Maison" });
  await olivier.api.post("/api/files/shares", {
    path: "shared/Files/Vacances",
    allow_download: true,
  });
  seed.log("2 folders and 4 files in shared/Files, a favorite and a share link");
}
