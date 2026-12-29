// Contacts: the family's address book (Gisèle keeps it), plus a few private ones.
import type { Seed } from "../context.ts";
import type { Row } from "../lib/api.ts";
import { day } from "../lib/dates.ts";

/** `MM-DD` of a day from today, with a birth year: a birthday that comes up soon. */
const birthday = (offset: number, year: number) => `${year}-${day(offset).slice(5)}`;

const PULLY = {
  label: "home",
  locality: "Pully",
  postal_code: "1009",
  region: "VD",
  country: "CH",
};

export default async function contacts(seed: Seed) {
  const { gisele, olivier, sebastien } = seed.users;
  const family = [
    {
      given_name: "Jacqueline",
      family_name: "Bossel",
      nickname: "Mamie",
      phones: [{ label: "home", value: "+41 21 728 44 10" }],
      emails: [{ label: "home", value: "jacqueline.bossel@bluewin.ch" }],
      addresses: [
        { ...PULLY, street: "Avenue C.-F. Ramuz 41", locality: "Lutry", postal_code: "1095" },
      ],
      birthday: birthday(9, 1951),
      tags: ["famille"],
      favorite: true,
    },
    {
      given_name: "Pierre",
      family_name: "Bossel",
      nickname: "Papi",
      phones: [{ label: "mobile", value: "+41 79 412 08 33" }],
      addresses: [
        { ...PULLY, street: "Avenue C.-F. Ramuz 41", locality: "Lutry", postal_code: "1095" },
      ],
      birthday: birthday(130, 1948),
      tags: ["famille"],
      favorite: true,
    },
    {
      given_name: "Claire",
      family_name: "Dubois",
      phones: [{ label: "mobile", value: "+41 78 655 21 90" }],
      emails: [{ label: "home", value: "claire.dubois@bluewin.ch" }],
      notes: "Maman de Léa (classe de Fanny).",
      birthday: birthday(2, 1984),
      tags: ["amis", "école"],
    },
    {
      prefix: "Dr",
      given_name: "Hélène",
      family_name: "Muller",
      organization: "Cabinet dentaire Dr Muller",
      job_title: "Médecin-dentiste",
      phones: [{ label: "work", value: "+41 21 711 52 30" }],
      emails: [{ label: "work", value: "rdv@dentiste-pully.ch" }],
      addresses: [{ ...PULLY, label: "work", street: "Avenue de Lavaux 82" }],
      tags: ["santé"],
    },
    {
      prefix: "Dr",
      given_name: "Marc",
      family_name: "Rochat",
      organization: "Centre médical de Pully",
      job_title: "Pédiatre",
      phones: [{ label: "work", value: "+41 21 729 11 00" }],
      tags: ["santé", "enfants"],
    },
    {
      kind: "organization",
      name: "Établissement primaire de Pully",
      organization: "Établissement primaire de Pully",
      phones: [{ label: "work", value: "+41 21 721 36 00" }],
      emails: [{ label: "work", value: "secretariat@ep-pully.ch" }],
      addresses: [{ ...PULLY, label: "work", street: "Avenue de Lavaux 30" }],
      tags: ["école"],
    },
    {
      given_name: "Nadia",
      family_name: "Ferreira",
      phones: [{ label: "mobile", value: "+41 76 203 48 17" }],
      notes: "Baby-sitter, disponible le mercredi et le week-end. CHF 18.-/h.",
      tags: ["enfants"],
    },
    {
      kind: "organization",
      name: "Sanitaire Leyvraz",
      organization: "Sanitaire Leyvraz Sàrl",
      phones: [{ label: "work", value: "+41 21 791 14 70" }],
      notes: "A changé le boiler en 2024.",
      tags: ["maison"],
    },
    {
      given_name: "Thomas",
      family_name: "Rey",
      phones: [{ label: "mobile", value: "+41 79 887 61 02" }],
      notes: "Voisin du 14, a un double des clés.",
      addresses: [{ ...PULLY, street: "Chemin des Vignes 14" }],
      tags: ["voisins"],
    },
    {
      kind: "organization",
      name: "Garage du Lac",
      organization: "Garage du Lac SA",
      phones: [{ label: "work", value: "+41 21 796 30 30" }],
      urls: [{ label: "work", value: "https://garagedulac.ch" }],
      tags: ["voiture"],
    },
  ];
  for (const c of family) await gisele.api.post<Row>("/api/contacts", { ...c, space: "family" });

  // Private ones: Olivier's colleague, Sébastien's friends.
  await olivier.api.post("/api/contacts", {
    given_name: "Julien",
    family_name: "Perrin",
    organization: "Buzzbrothers",
    job_title: "Lead developer",
    emails: [{ label: "work", value: "julien.perrin@example.ch" }],
    space: "mine",
  });
  for (const [given_name, family_name, phone] of [
    ["Luca", "Moretti", "+41 79 300 12 45"],
    ["Inès", "Favre", "+41 78 912 77 03"],
  ] as const)
    await sebastien.api.post("/api/contacts", {
      given_name,
      family_name,
      phones: [{ label: "mobile", value: phone }],
      tags: ["foot"],
      space: "mine",
    });
  // The family's contacts for the babysitter, who has no account; the notes stay private.
  const books =
    await gisele.api.get<(Row & { is_default: boolean; name: string })[]>("/api/contact-books");
  await gisele.api.post("/api/contact-shares", {
    address_book_ids: books.filter((b) => b.is_default && b.name === "Family").map((b) => b.id),
  });
  seed.log(`${family.length} Family contacts, 3 private ones, and a link to the Family's`);
}
