// Inbox: things dropped in to sort later (more arrive from the fake mailboxes).
import type { Seed } from "../context.ts";
import { dmy } from "../lib/dates.ts";
import { invoicePdf, letterPdf, qrRef } from "../lib/docs.ts";

export default async function inbox(seed: Seed) {
  const { olivier, gisele } = seed.users;
  await olivier.api.upload(
    "/api/inbox",
    {
      name: "Scan-amende.pdf",
      type: "application/pdf",
      bytes: invoicePdf({
        issuer: { name: "Police Est lausannois", lines: ["Route de Lausanne 88", "1096 Cully"] },
        title: "Amende d'ordre",
        number: "AO-55120-26",
        issued: dmy(-4),
        due: dmy(26),
        items: [["Stationnement au-delà de la durée autorisée, Pully, Place Neuve", 4_000]],
        iban: "CH21 0076 7000 S528 2121 0",
        reference: qrRef(5512026),
      }),
    },
    { note: "Trouvé sur le pare-brise", source: "app" },
  );
  await gisele.api.upload(
    "/api/inbox",
    {
      name: "Inscription-judo.pdf",
      type: "application/pdf",
      bytes: letterPdf(
        { name: "Judo Club Pully", lines: ["Case postale 12", "1009 Pully"] },
        "Inscription saison prochaine",
        [
          "Cotisation annuelle enfant: CHF 280.-",
          "Entraînements: mardi 17h-18h, salle Arnold Reymond",
        ],
      ),
    },
    { note: "Pour Fanny?" },
  );
  seed.log("2 items in the Inbox");
}
