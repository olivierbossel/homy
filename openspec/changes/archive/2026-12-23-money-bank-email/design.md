## Context
Bank emails carry a camt/CSV/OFX file or a PDF. We have no real PostFinance samples yet, so the
PDF reader is generic: keywords for the closing balance in EN/FR/DE/IT, and AI extraction when the
household has AI on.

## Decisions
- **Balance from the text first.** A closing-balance line (`Neuer Saldo`, `Nouveau solde`,
  `Closing balance`, …) gives the amount (last amount on the line) and day (a date on the line,
  else the latest date in the text no later than the email). The AI's reading only fills what the
  text didn't give, and gives the movements. An IBAN from AI must pass its mod-97 check.
- **Accounts by IBAN.** Compared without spaces, case-insensitive, among accounts the member sees.
  A new one goes to the member's own space (moving it to Family is the member's choice).
- **Documents only when on.** The PDF is uploaded as a `statement` document and linked from the
  balance (`source_document_id`) only when the member has Documents.
- **Failures are visible.** A PDF without a balance or movements, or a statement without an IBAN,
  fails the message with the reason shown in Settings → Email.
- **AI limits.** The member's monthly scan limit applies (`UsageKind::Scan`); over it, the text
  reading is used alone.
- **Default monitor stays Bills.** Bank statements are picked on purpose, ideally with a sender
  filter.

## Risks
- Bank PDFs with several accounts or unusual layouts: the AI path handles more; real samples will
  tune the keywords.
