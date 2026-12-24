// Realistic Swiss paperwork as PDFs: invoices with an IBAN and reference, letters, contracts.
import { chf, type PdfLine, pdf } from "./pdf.ts";

export interface Party {
  name: string;
  lines: string[];
}

export const HOME: Party = {
  name: "Famille Bossel",
  lines: ["Chemin des Vignes 12", "1009 Pully"],
};

export interface InvoiceDoc {
  issuer: Party;
  to?: Party;
  title?: string;
  number: string;
  /** `DD.MM.YYYY` */
  issued: string;
  due: string;
  items: [label: string, minor: number][];
  iban: string;
  reference: string;
  vat?: boolean;
}

export function invoicePdf(d: InvoiceDoc): Buffer {
  const to = d.to ?? HOME;
  const total = d.items.reduce((s, [, m]) => s + m, 0);
  const lines: (string | PdfLine)[] = [
    { text: d.issuer.name, size: 16, bold: true },
    ...d.issuer.lines,
    { text: to.name, gap: 2 },
    ...to.lines,
    { text: `${d.title ?? "Facture"} ${d.number}`, size: 14, bold: true, gap: 2 },
    `Date de facture: ${d.issued}`,
    `Échéance: ${d.due}`,
    { text: "Désignation", bold: true, gap: 1 },
    ...d.items.map(([label, m]) => `${label.padEnd(60, " ")} ${chf(m)}`),
    ...(d.vat ? [`dont TVA 8.1%: ${chf(Math.round((total * 8.1) / 108.1))}`] : []),
    { text: `Total à payer: ${chf(total)}`, size: 12, bold: true, gap: 1 },
    { text: "Paiement", bold: true, gap: 2 },
    `Compte / Payable à: ${d.iban}`,
    d.issuer.name,
    `Référence: ${d.reference}`,
    `Montant: ${chf(total)}`,
  ];
  return pdf(lines);
}

export function letterPdf(from: Party, title: string, body: string[], to: Party = HOME): Buffer {
  return pdf([
    { text: from.name, size: 14, bold: true },
    ...from.lines,
    { text: to.name, gap: 2 },
    ...to.lines,
    { text: title, size: 13, bold: true, gap: 2 },
    ...body.map((text, i) => ({ text, gap: i === 0 ? 1 : 0 })),
  ]);
}

/** A QR-bill style reference (27 digits) made from a seed number. */
export function qrRef(n: number): string {
  const digits = String(n).padStart(26, "0");
  // Recursive mod-10 check digit, as Swiss payment references use.
  const table = [0, 9, 4, 6, 8, 2, 7, 1, 3, 5];
  let carry = 0;
  for (const c of digits) carry = table[(carry + Number(c)) % 10] ?? 0;
  const ref = digits + String((10 - carry) % 10);
  return ref.replace(/^(\d{2})(\d{5})(\d{5})(\d{5})(\d{5})(\d{5})$/, "$1 $2 $3 $4 $5 $6");
}
