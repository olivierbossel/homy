## Context
Balances in Money are what the bank stated (`account_balances`), never sums of transactions.
Accounts and goals live in a space: Family, or a member's own.

## Decisions
- **Goals follow stated balances.**
  - A linked goal's saved amount is the account's latest balance, with its date.
  - A Family goal may only follow a Family account, so it never shows a private balance.
  - If the viewer can't see the linked account, the goal falls back to the amount entered by hand.
  - The monthly amount counts the target month too: the remainder is divided by the months from
    now to the target month, both included.
- **One formula for shared balances.**
  - A member's balance is what they paid minus their shares.
  - A settlement is an expense whose only share belongs to the receiver, so settling needs no
    special case.
  - Shared expenses belong to the household, not a space: every member with Money sees them.
  - The linked transaction is only shown to members who see its account.
- **Settle up** is greedy: the largest debtor pays the largest creditor, per currency. It gives at
  most n−1 payments.
- **Net worth** takes, for each month-end (today for the current month), the latest balance on or
  before it. A loan counts as minus its absolute value. There is no currency conversion: one line
  per currency, the household's first.
- **Tax profiles are data.**
  - Each country lists groups. A group has a category key list, whole-word keywords and a
    reference in the country's own words.
  - Keywords win over categories, so a 3a deposit booked as a transfer still lands in pension.
  - Transfers between own accounts only count when a keyword says where they went.
  - Group names are translated by clients; references stay in the country's language.
- **The notice is server text** in the member's language (`lang`), so the PDF and CSV carry it
  too. The app shows it as a `role="note"` above the report, whatever the state.
- **The PDF** is a small text writer (Helvetica and Helvetica-Bold, WinAnsi) next to the scan
  writer, with no new crate. The notice sits at the top and in every page's footer.
- **CSV cells** starting with `= + - @` are prefixed with `'`, so a payee can't run as a
  spreadsheet formula.

## Risks
- Country rules change every year and differ by canton or state. The profiles only group
  payments; they never compute a deduction. The notice says so.
- Keyword matching can misplace a payment: the report lists every line, so members can check.
