// ISO 20022 camt.053 statements, what Swiss banks export: imported like a member's own file.

export interface Booking {
  date: string;
  /** Negative for a debit. */
  amount_minor: number;
  /** The other party (creditor for a debit, debtor for a credit). */
  party: string;
  /** Unstructured remittance text. */
  info?: string;
}

const esc = (s: string) =>
  s.replace(/[&<>]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c] ?? c);
const amt = (minor: number) => (Math.abs(minor) / 100).toFixed(2);

/** A statement for `iban` ending with `closing_minor` on `closing_date`. */
export function camt053(opts: {
  iban: string;
  closing_minor: number;
  closing_date: string;
  bookings: Booking[];
}): string {
  const entries = opts.bookings
    .map((b, i) => {
      const debit = b.amount_minor < 0;
      const side = debit ? "Cdtr" : "Dbtr";
      return `<Ntry><Amt Ccy="CHF">${amt(b.amount_minor)}</Amt><CdtDbtInd>${debit ? "DBIT" : "CRDT"}</CdtDbtInd>
<BookgDt><Dt>${b.date}</Dt></BookgDt><ValDt><Dt>${b.date}</Dt></ValDt><AcctSvcrRef>DEV-${opts.iban.slice(-4)}-${b.date}-${i}</AcctSvcrRef>
<NtryDtls><TxDtls><RltdPties><${side}><Nm>${esc(b.party)}</Nm></${side}></RltdPties>${
        b.info ? `<RmtInf><Ustrd>${esc(b.info)}</Ustrd></RmtInf>` : ""
      }</TxDtls></NtryDtls><AddtlNtryInf>${esc(b.party)}</AddtlNtryInf></Ntry>`;
    })
    .join("\n");
  return `<?xml version="1.0" encoding="UTF-8"?>
<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.08"><BkToCstmrStmt><Stmt>
<Acct><Id><IBAN>${opts.iban}</IBAN></Id><Ccy>CHF</Ccy></Acct>
<Bal><Tp><CdOrPrtry><Cd>CLBD</Cd></CdOrPrtry></Tp><Amt Ccy="CHF">${amt(opts.closing_minor)}</Amt><CdtDbtInd>${
    opts.closing_minor < 0 ? "DBIT" : "CRDT"
  }</CdtDbtInd><Dt><Dt>${opts.closing_date}</Dt></Dt></Bal>
${entries}
</Stmt></BkToCstmrStmt></Document>`;
}
