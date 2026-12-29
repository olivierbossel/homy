// What the fake IMAP server holds for each mailbox. `pnpm server` loads it at start, in
// this order (UIDs follow it, so add new mail at the end of a list).

import { atDate, dmy } from "./lib/dates.ts";
import { invoicePdf, letterPdf, qrRef } from "./lib/docs.ts";
import { type Mail, mime } from "./lib/mail.ts";
import { USERS } from "./users.ts";

/** An invitation by email, as calendar apps send it. */
function invitation(to: string, title: string, place: string, offset: number) {
  const at = (time: string) =>
    `${atDate(offset, time).toISOString().replace(/[-:]/g, "").slice(0, 15)}Z`;
  const ics = [
    "BEGIN:VCALENDAR",
    "VERSION:2.0",
    "METHOD:REQUEST",
    "BEGIN:VEVENT",
    `UID:dev-${offset}-invitation@dev.homy`,
    `DTSTAMP:${at("08:00")}`,
    `DTSTART:${at("19:00")}`,
    `DTEND:${at("22:00")}`,
    `SUMMARY:${title}`,
    `LOCATION:${place}`,
    "ORGANIZER;CN=Marc Rochat:mailto:marc.rochat@bluewin.ch",
    `ATTENDEE;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:${to}`,
    "END:VEVENT",
    "END:VCALENDAR",
    "",
  ].join("\r\n");
  return { name: "invite.ics", type: "text/calendar", bytes: Buffer.from(ics) };
}

const pdfFile = (name: string, bytes: Buffer) => ({ name, type: "application/pdf", bytes });

function olivier(): Mail[] {
  const to = `${USERS.olivier.name} <${USERS.olivier.email}>`;
  return [
    {
      from: "Romande Energie <factures@romande-energie.ch>",
      to,
      subject: "Votre facture d'électricité",
      date: atDate(-24, "06:12"),
      text: "Bonjour,\n\nVotre facture d'électricité pour la période écoulée est disponible en annexe.\n\nRomande Energie",
      attachments: [
        pdfFile(
          "Facture-RE-2041187.pdf",
          invoicePdf({
            issuer: { name: "Romande Energie SA", lines: ["Rue de Lausanne 53", "1110 Morges"] },
            number: "2041187",
            issued: dmy(-25),
            due: dmy(5),
            items: [
              ["Électricité, 3 mois (912 kWh)", 21_480],
              ["Acheminement réseau", 6_210],
              ["Taxes et redevances", 1_890],
            ],
            iban: "CH56 0483 5012 3456 7800 9",
            reference: qrRef(2041187),
            vat: true,
          }),
        ),
      ],
    },
    {
      from: "Netflix <info@account.netflix.com>",
      to,
      subject: "Your Netflix membership has been renewed",
      date: atDate(-12, "03:40"),
      text: "Hi Olivier,\n\nThanks for being a member. Your Standard plan was renewed for CHF 18.90.\n\nNext billing date: in one month.\n\n— Netflix",
    },
    {
      from: "Swisscom <rechnung@swisscom.ch>",
      to,
      subject: "Votre facture Swisscom est disponible",
      date: atDate(-8, "07:05"),
      text: "Bonjour Monsieur Bossel,\n\nVotre facture blue Internet & TV est disponible. Vous la trouverez en pièce jointe.\n\nMeilleures salutations\nSwisscom",
      attachments: [
        pdfFile(
          "Swisscom-Facture.pdf",
          invoicePdf({
            issuer: { name: "Swisscom (Suisse) SA", lines: ["Case postale", "3050 Berne"] },
            number: "S-88123097",
            issued: dmy(-9),
            due: dmy(21),
            items: [
              ["blue Internet L", 6_990],
              ["blue TV M", 2_500],
              ["Mobile blue Europe (2 cartes)", 13_000],
            ],
            iban: "CH42 0900 0000 3000 3100 2",
            reference: qrRef(88123097),
            vat: true,
          }),
        ),
      ],
    },
    {
      from: "Digitec Galaxus <noreply@digitecgalaxus.ch>",
      to,
      subject: "Ta commande 71928344 a été expédiée",
      date: atDate(-5, "16:47"),
      text: "Salut Olivier,\n\nTa commande est en route: Logitech MX Keys S, Anker chargeur 65W.\nLa facture est jointe.\n\nDigitec Galaxus",
      attachments: [
        pdfFile(
          "Facture_71928344.pdf",
          invoicePdf({
            issuer: {
              name: "Digitec Galaxus AG",
              lines: ["Pfingstweidstrasse 60b", "8005 Zürich"],
            },
            number: "71928344",
            issued: dmy(-5),
            due: dmy(25),
            items: [
              ["Logitech MX Keys S, clavier", 10_990],
              ["Anker 735 chargeur 65W", 4_490],
            ],
            iban: "CH08 0070 0110 0061 1600 2",
            reference: qrRef(71928344),
            vat: true,
          }),
        ),
      ],
    },
    {
      from: "Groupe Mutuel <primes@groupemutuel.ch>",
      to,
      subject: "Primes d'assurance maladie — famille Bossel",
      date: atDate(-3, "09:30"),
      text: "Madame, Monsieur,\n\nVeuillez trouver en annexe la facture des primes du mois prochain pour votre famille.\n\nGroupe Mutuel",
      attachments: [
        pdfFile(
          "Primes-GroupeMutuel.pdf",
          invoicePdf({
            issuer: {
              name: "Groupe Mutuel Assurances",
              lines: ["Rue des Cèdres 5", "1919 Martigny"],
            },
            title: "Facture de primes",
            number: "GM-4471-2209",
            issued: dmy(-3),
            due: dmy(27),
            items: [
              ["LAMal Olivier Bossel (franchise 2500)", 38_640],
              ["LAMal Gisèle Bossel (franchise 1500)", 41_270],
              ["LAMal Sébastien Bossel (jeune adulte)", 33_150],
              ["LAMal Fanny Bossel (enfant)", 11_820],
              ["LCA Complémentaire famille", 9_600],
            ],
            iban: "CH15 3000 0001 1900 0811 7",
            reference: qrRef(44712209),
          }),
        ),
      ],
    },
    {
      from: "La Vaudoise <service@vaudoise.ch>",
      to,
      subject: "Votre nouvelle police d'assurance véhicule",
      date: atDate(-2, "11:02"),
      text: "Bonjour,\n\nSuite à votre demande, voici votre police d'assurance pour la Skoda Octavia (VD 412 773).\n\nVaudoise Assurances",
      attachments: [
        pdfFile(
          "Police-Vaudoise-VD412773.pdf",
          letterPdf(
            { name: "Vaudoise Assurances", lines: ["Place de Milan", "1001 Lausanne"] },
            "Police d'assurance véhicule n° 7.412.773",
            [
              "Véhicule: Skoda Octavia Combi 2.0 TDI, plaques VD 412 773",
              "Couverture: responsabilité civile, casco complète, assistance",
              `Début du contrat: ${dmy(-2)}   Échéance annuelle: ${dmy(363)}`,
              "Prime annuelle: CHF 1'184.40, payable en 2 fois",
              "Franchise casco: CHF 500.-",
            ],
          ),
        ),
      ],
    },
    {
      from: "Le Temps <newsletter@letemps.ch>",
      to,
      subject: "L'essentiel du jour",
      date: atDate(-1, "06:30"),
      text: "Les titres du jour, nos analyses et le dessin de Chappatte.",
    },
    {
      from: "Marc Rochat <marc.rochat@bluewin.ch>",
      to,
      subject: "Invitation: Souper d'équipe",
      date: atDate(0, "07:30"),
      text: "Salut Olivier,\n\nOn se retrouve pour le souper d'équipe. Tu viens?\n\nMarc",
      attachments: [
        invitation(USERS.olivier.email, "Souper d'équipe", "Café Romand\\, Lausanne", 9),
      ],
    },
  ];
}

function gisele(): Mail[] {
  const to = `${USERS.gisele.name} <${USERS.gisele.email}>`;
  return [
    {
      from: "Spotify <no-reply@spotify.com>",
      to,
      subject: "Ton reçu Spotify",
      date: atDate(-15, "02:10"),
      text: "Merci! Spotify Premium Family: CHF 22.95, payé avec ta carte.\nProchain paiement dans un mois.",
    },
    {
      from: "Serafe AG <info@serafe.ch>",
      to,
      subject: "Facture redevance radio-télévision",
      date: atDate(-10, "08:00"),
      text: "Madame,\n\nVous trouverez ci-joint votre facture annuelle de redevance de radio-télévision.\n\nSerafe AG",
      attachments: [
        pdfFile(
          "Serafe-Facture.pdf",
          invoicePdf({
            issuer: { name: "Serafe AG", lines: ["Case postale", "8010 Zürich"] },
            to: { name: "Gisèle Bossel", lines: ["Chemin des Vignes 12", "1009 Pully"] },
            number: "RF-2026-0094321",
            issued: dmy(-10),
            due: dmy(50),
            items: [["Redevance de radio-télévision, ménage privé, 12 mois", 33_500]],
            iban: "CH76 0900 0000 8504 6644 6",
            reference: qrRef(94321),
          }),
        ),
      ],
    },
    {
      from: "École primaire de Pully <secretariat@ep-pully.ch>",
      to,
      subject: "Circulaire: camp de ski des 7P",
      date: atDate(-6, "13:15"),
      text: "Chers parents,\n\nVous trouverez en annexe les informations sur le camp de ski de la classe de Fanny.\n\nLe secrétariat",
      attachments: [
        pdfFile(
          "Circulaire-camp-de-ski.pdf",
          letterPdf(
            {
              name: "Établissement primaire de Pully",
              lines: ["Avenue de Lavaux 30", "1009 Pully"],
            },
            "Camp de ski des classes de 7P",
            [
              "Lieu: Les Diablerets, Chalet Les Mélèzes",
              `Dates: du ${dmy(40)} au ${dmy(44)}`,
              "Participation des parents: CHF 180.- (à verser avant le départ)",
              "Matériel: skis ou snowboard, casque obligatoire, habits chauds.",
              "Merci de retourner le talon d'inscription signé.",
            ],
          ),
        ),
      ],
    },
    {
      from: "Cabinet dentaire Dr Muller <rdv@dentiste-pully.ch>",
      to,
      subject: "Rappel de votre rendez-vous",
      date: atDate(-2, "17:40"),
      text: `Bonjour Madame Bossel,\n\nNous vous rappelons votre rendez-vous de contrôle le ${dmy(6)} à 14h30 au cabinet du Dr Muller, Avenue de Lavaux 82, Pully.\n\nEn cas d'empêchement, merci de nous avertir 24h à l'avance.`,
    },
    {
      from: "Claire Dubois <claire.dubois@bluewin.ch>",
      to,
      subject: "Anniversaire de Léa samedi!",
      date: atDate(-1, "20:05"),
      text: "Coucou Gisèle,\n\nLéa fête ses 12 ans samedi, Fanny est la bienvenue dès 14h chez nous. On s'occupe du goûter!\n\nBises, Claire",
    },
  ];
}

/** Every mailbox: its login (the member's address) and raw messages with their date. */
export function mailboxes(): Map<string, { raw: string; date: string }[]> {
  const out = new Map<string, { raw: string; date: string }[]>();
  const add = (login: string, mails: Mail[]) =>
    out.set(
      login,
      mails.map((m) => ({ raw: mime(m), date: m.date.toISOString() })),
    );
  add(USERS.olivier.email, olivier());
  add(USERS.gisele.email, gisele());
  return out;
}
