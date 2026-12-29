// The Files area: plain folders and files of any type, next to Photos and Documents.
import { PDFDocument, StandardFonts } from "@cantoo/pdf-lib";
import type { Seed } from "../context.ts";
import { letterPdf } from "../lib/docs.ts";

const csv = [
  "Pièce;Largeur (cm);Hauteur (cm)",
  "Salon;420;250",
  "Cuisine;310;250",
  "Chambre Fanny;290;245",
].join("\n");

/** The school's form for a day out: fields to fill in, and a line to sign on. */
async function schoolForm(): Promise<Uint8Array> {
  const d = await PDFDocument.create();
  const page = d.addPage([595, 842]);
  const font = await d.embedFont(StandardFonts.Helvetica);
  const bold = await d.embedFont(StandardFonts.HelveticaBold);
  const write = (text: string, y: number, size = 11, f = font) =>
    page.drawText(text, { x: 60, y, size, font: f });
  write("École primaire de Pully", 770);
  write("Autorisation de sortie", 725, 20, bold);
  write("Course d'école au Signal de Bougy, retour vers 16h30.", 695);
  const form = d.getForm();
  const field = (label: string, name: string, y: number) => {
    write(label, y + 6);
    form.createTextField(name).addToPage(page, { x: 200, y, width: 300, height: 22 });
  };
  field("Nom de l'enfant", "enfant", 640);
  field("Classe", "classe", 605);
  field("Téléphone d'un parent", "telephone", 570);
  form.createCheckBox("nage").addToPage(page, { x: 60, y: 530, width: 14, height: 14 });
  page.drawText("Mon enfant sait nager", { x: 84, y: 533, size: 11, font });
  write("Date et signature", 440);
  page.drawLine({ start: { x: 200, y: 436 }, end: { x: 500, y: 436 }, thickness: 0.7 });
  return d.save();
}

/** A signature, as if drawn on the pad: a loop, a wave and a line under it. */
const signature = {
  width: 600,
  height: 240,
  strokes: [
    Array.from({ length: 80 }, (_, i) => {
      const a = i / 7;
      return [
        Math.round(90 + i * 5 + Math.sin(a) * 34),
        Math.round(125 - Math.cos(a) * (58 - i * 0.45)),
      ];
    }).flat(),
    [110, 196, 300, 184, 520, 176],
  ],
};

export default async function files(seed: Seed) {
  const { olivier, gisele } = seed.users;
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
  await put(
    "shared/Files/Maison",
    "École/autorisation-sortie.pdf",
    "application/pdf",
    await schoolForm(),
  );
  await olivier.api.post("/api/me/signatures", signature);
  await folder("shared/Files", "Vacances");
  await put(
    "shared/Files/Vacances",
    "liste-valise.md",
    "text/markdown",
    "# Valise\n- Passeports\n- Chargeurs\n",
  );
  // Gisèle completed the packing list: it has an earlier version.
  const trip = await olivier.api.get<{ files: { name: string; item_id: string }[] }>(
    `/api/files/tree?path=${encodeURIComponent("shared/Files/Vacances")}`,
  );
  const list = trip.files.find((f) => f.name === "liste-valise.md");
  if (list)
    await gisele.api.upload(
      `/api/files/items/${list.item_id}/content`,
      {
        name: "liste-valise.md",
        type: "text/markdown",
        bytes:
          "# Valise\n\n- [x] Passeports\n- [ ] Chargeurs\n- [ ] Crème solaire\n\n## Pour Fanny\n\n- [ ] Doudou\n- [ ] **Médicaments**, dans le sac à main\n",
      },
      {},
      "PUT",
    );
  // Olivier keeps the house folder at hand, and shares the packing list with a link.
  await olivier.api.post("/api/files/favorites", { path: "shared/Files/Maison" });
  await olivier.api.post("/api/files/shares", {
    path: "shared/Files/Vacances",
    label: "Grands-parents",
    allow_download: true,
  });
  seed.log("2 folders and 5 files in shared/Files, a favorite, a share link and a signature");
}
