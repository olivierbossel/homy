## MODIFIED Requirements

### Requirement: Statement import
The server SHALL import camt.053, camt.052, camt.054, OFX, CSV and PDF statements into an account. It
SHALL detect the format, columns, date format and number format by itself, and SHALL skip
transactions already imported. When the statement states a closing balance (camt `CLBD`, else
`CLAV`; OFX `LEDGERBAL`) it SHALL record it as the account's balance for that day. A statement with
a balance and no lines SHALL be accepted. A PDF statement SHALL give its closing balance from its
text (and with AI, when set up, its movements), and SHALL be kept as a `statement` document linked
from that balance when Documents is on.

#### Scenario: Swiss CSV
- **WHEN** a `;`-separated CSV with columns `Datum;Buchungstext;Belastung;Gutschrift` and dates
  like `03.12.2026` is imported
- **THEN** debits become negative amounts, and the count of imported transactions is returned

#### Scenario: Overlapping re-import
- **WHEN** the same statement is imported twice
- **THEN** the second import adds nothing and reports every row as a duplicate

#### Scenario: Identical rows
- **WHEN** a file has two identical coffee purchases on the same day
- **THEN** both are imported

#### Scenario: Closing balance
- **WHEN** a camt.053 with a `CLBD` balance of 2500.00 CHF on 2026-12-10 is imported
- **THEN** the account's balance is 250000 as of 2026-12-10, from a statement

#### Scenario: PDF statement
- **WHEN** a PDF whose text ends with `Neuer Saldo per 22.12.2026 CHF -120.50` is imported
- **THEN** the account's balance is -12050 from a statement, linked to the kept PDF
