// Documents: the family's paperwork in folders, and each member's own papers.
import type { Member, Seed } from "../context.ts";
import type { Row } from "../lib/api.ts";
import { dmy } from "../lib/dates.ts";
import { HOME, invoicePdf, letterPdf, qrRef } from "../lib/docs.ts";
import { pdf } from "../lib/pdf.ts";

interface Doc {
  title: string;
  file: string;
  bytes: Buffer;
  tags?: string[];
}

async function folder(m: Member, name: string, space: string, parent_id?: string): Promise<string> {
  return (await m.api.post<Row>("/api/folders", { name, space, parent_id })).id;
}

async function put(m: Member, space: string, folder_id: string | undefined, d: Doc) {
  await m.api.upload(
    "/api/documents",
    { name: d.file, type: "application/pdf", bytes: d.bytes },
    {
      space,
      title: d.title,
      ...(folder_id ? { folder_id } : {}),
      ...(d.tags ? { tags: d.tags.join(",") } : {}),
    },
  );
}

const REGIE = { name: "Régie Galland & Cie SA", lines: ["Avenue de la Gare 50", "1003 Lausanne"] };

export default async function documents(seed: Seed) {
  const { olivier, gisele, sebastien, fanny } = seed.users;
  const fam = "family";
  const housing = await folder(olivier, "Logement", fam);
  const insurance = await folder(olivier, "Assurances", fam);
  const taxes = await folder(olivier, "Impôts", fam);
  const taxes2025 = await folder(olivier, "2025", fam, taxes);
  const school = await folder(gisele, "École", fam);
  const health = await folder(gisele, "Santé", fam);
  const car = await folder(olivier, "Voiture", fam);

  await put(olivier, fam, housing, {
    title: "Bail à loyer Chemin des Vignes 12",
    file: "Bail-a-loyer.pdf",
    tags: ["contrat"],
    bytes: letterPdf(REGIE, "Contrat de bail à loyer pour habitation", [
      "Objet: appartement de 5.5 pièces, 2e étage, Chemin des Vignes 12, 1009 Pully",
      "Locataires: Olivier et Gisèle Bossel",
      "Début du bail: 01.04.2019, renouvelable d'année en année",
      "Loyer mensuel net: CHF 2'150.-   Acompte de charges: CHF 230.-",
      "Garantie de loyer: CHF 6'450.- (Swisscaution)",
      "Préavis de résiliation: 3 mois pour la fin d'un trimestre",
    ]),
  });
  await put(olivier, fam, housing, {
    title: "Décompte de charges",
    file: "Decompte-charges.pdf",
    bytes: invoicePdf({
      issuer: REGIE,
      title: "Décompte de charges",
      number: "DC-1009-12",
      issued: dmy(-60),
      due: dmy(-30),
      items: [
        ["Chauffage et eau chaude", 241_200],
        ["Acomptes versés", -276_000],
      ],
      iban: "CH93 0076 2011 6238 5295 7",
      reference: qrRef(100912),
    }),
  });
  await put(olivier, fam, insurance, {
    title: "Assurance ménage et RC Vaudoise",
    file: "Police-menage-RC.pdf",
    tags: ["contrat", "assurance"],
    bytes: letterPdf(
      { name: "Vaudoise Assurances", lines: ["Place de Milan", "1001 Lausanne"] },
      "Police ménage et responsabilité civile n° 5.881.204",
      [
        "Somme d'assurance ménage: CHF 120'000.-",
        "Responsabilité civile privée: CHF 5'000'000.-, famille",
        "Prime annuelle: CHF 712.20",
        "Échéance: 31 décembre, résiliable 3 mois avant",
      ],
    ),
  });
  await put(olivier, fam, taxes2025, {
    title: "Déclaration d'impôts 2025",
    file: "Declaration-impots-2025.pdf",
    tags: ["impôts"],
    bytes: pdf([
      { text: "Canton de Vaud — Administration cantonale des impôts", bold: true, size: 12 },
      "Déclaration d'impôt 2025 des personnes physiques",
      { text: "Contribuables: Olivier et Gisèle Bossel, Pully", gap: 1 },
      "Revenu imposable: CHF 148'300.-",
      "Fortune imposable: CHF 62'000.-",
      "Déductions: 3e pilier A CHF 7'056.-, frais de garde CHF 3'200.-",
    ]),
  });
  await put(olivier, fam, taxes2025, {
    title: "Attestation 3e pilier 2025",
    file: "Attestation-3a-2025.pdf",
    tags: ["impôts"],
    bytes: letterPdf(
      { name: "VIAC", lines: ["Terzo Vorsorgestiftung der WIR Bank", "4002 Basel"] },
      "Attestation de versements 2025",
      ["Titulaire: Olivier Bossel", "Versements 2025: CHF 7'056.-"],
    ),
  });
  await put(olivier, fam, car, {
    title: "Permis de circulation Skoda Octavia",
    file: "Permis-circulation.pdf",
    tags: ["voiture"],
    bytes: letterPdf(
      {
        name: "Service des automobiles et de la navigation",
        lines: ["Avenue du Grey 110", "1018 Lausanne"],
      },
      "Permis de circulation",
      ["Plaques: VD 412 773", "Véhicule: Skoda Octavia Combi 2.0 TDI", "Détenteur: Olivier Bossel"],
    ),
  });
  await put(gisele, fam, school, {
    title: "Bulletin scolaire de Fanny, 1er semestre",
    file: "Bulletin-Fanny-S1.pdf",
    tags: ["école", "Fanny"],
    bytes: letterPdf(
      { name: "Établissement primaire de Pully", lines: ["Avenue de Lavaux 30", "1009 Pully"] },
      "Bulletin scolaire 7P, 1er semestre",
      [
        "Élève: Fanny Bossel",
        "Français: 5   Mathématiques: 5.5   Allemand: 4.5",
        "Sciences: 5   Arts visuels: 6",
      ],
    ),
  });
  await put(gisele, fam, health, {
    title: "Carnet de vaccination de Fanny",
    file: "Vaccinations-Fanny.pdf",
    tags: ["santé", "Fanny"],
    bytes: pdf([
      { text: "Carnet de vaccination", bold: true, size: 14 },
      "Fanny Bossel, née le 14.03.2014",
      { text: "DTPa-IPV-Hib-HBV: 2014, 2014, 2015", gap: 1 },
      "ROR: 2015, 2016",
      "Méningocoques C: 2015",
      "dTpa-IPV rappel: 2021",
    ]),
  });

  // Private papers.
  await put(gisele, "mine", undefined, {
    title: "Contrat de travail Commune de Pully",
    file: "Contrat-travail-Gisele.pdf",
    bytes: letterPdf(
      { name: "Commune de Pully", lines: ["Avenue du Prieuré 2", "1009 Pully"] },
      "Contrat de travail de durée indéterminée",
      [
        "Fonction: Responsable culturelle",
        "Taux d'activité: 60%",
        "Salaire annuel brut: CHF 62'400.-",
      ],
      { name: "Gisèle Bossel", lines: HOME.lines },
    ),
  });
  // The insurance papers for their adviser, who may put new ones there.
  await olivier.api.post("/api/files/shares", {
    folder_id: insurance,
    name: "Assurances, pour notre conseiller",
    allow_edit: true,
  });
  const sebFolder = await folder(sebastien, "Études", "mine");
  await put(sebastien, "mine", sebFolder, {
    title: "Attestation d'immatriculation UNIL",
    file: "Attestation-UNIL.pdf",
    bytes: letterPdf(
      { name: "Université de Lausanne", lines: ["Service des immatriculations", "1015 Lausanne"] },
      "Attestation d'immatriculation",
      ["Sébastien Bossel est immatriculé en Bachelor en informatique, 2e année."],
      { name: "Sébastien Bossel", lines: HOME.lines },
    ),
  });
  await put(sebastien, "mine", undefined, {
    title: "Fiche de salaire job d'été",
    file: "Fiche-salaire.pdf",
    bytes: invoicePdf({
      issuer: { name: "Paléo Festival Nyon", lines: ["Route de Saint-Cergue 312", "1260 Nyon"] },
      to: { name: "Sébastien Bossel", lines: HOME.lines },
      title: "Décompte de salaire",
      number: "P-2026-118",
      issued: dmy(-150),
      due: dmy(-150),
      items: [
        ["Heures: 96 h à CHF 25.-", 240_000],
        ["AVS/AI/APG 5.3%", -12_720],
      ],
      iban: "CH93 0076 2011 6238 5295 7",
      reference: qrRef(2026118),
    }),
  });
  // In German, to try Translate on.
  await put(olivier, fam, housing, {
    title: "Heizungsablesung in Ihrer Wohnung",
    file: "Heizungsablesung.pdf",
    bytes: letterPdf(
      { name: "Wärmetechnik Brunner AG", lines: ["Industriestrasse 8", "3018 Bern"] },
      "Ablesung der Heizkostenverteiler",
      [
        "Sehr geehrte Damen und Herren",
        `Unser Mitarbeiter liest die Heizkostenverteiler am ${dmy(12)} zwischen 8 und 10 Uhr ab.`,
        "Bitte sorgen Sie dafür, dass alle Heizkörper frei zugänglich sind.",
        "Sind Sie verhindert, rufen Sie uns bis drei Tage vorher an: 031 555 01 20.",
        "Ein zweiter Termin kostet CHF 45.-.",
        "Freundliche Grüsse",
      ],
    ),
  });
  // Fanny is a child: what she shares with the Family waits for a parent's OK.
  await put(fanny, "mine", undefined, {
    title: "Exposé sur les abeilles",
    file: "Expose-abeilles.pdf",
    bytes: pdf([
      { text: "Les abeilles", bold: true, size: 16 },
      "par Fanny Bossel, 7P",
      { text: "Une ruche compte jusqu'à 50'000 abeilles.", gap: 1 },
      "La reine pond jusqu'à 2'000 oeufs par jour.",
    ]),
  });
  await put(fanny, fam, undefined, {
    title: "Liste pour le camp de ski",
    file: "Liste-camp-ski.pdf",
    bytes: pdf([
      { text: "Mon sac pour le camp", bold: true, size: 14 },
      "- skis, bâtons, chaussures, casque",
      "- 2 pulls, collants de ski, bonnet, gants",
      "- pyjama, brosse à dents, doudou",
    ]),
  }).catch((e: Error) => seed.warn(`Fanny's shared document: ${e.message}`));
  seed.log(
    "7 Family folders, 9 Family documents, 6 private ones (Fanny's shared one awaits approval)",
  );
}
