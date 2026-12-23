## Decisions
- **Linking after each write, not in each query.** `link_pending` links every row of the household
  that has no merchant yet (transactions, bills, subscriptions, read documents), applies merchant
  categories and matches bills. It runs after imports, transaction/bill/subscription writes and inbox
  filing, best effort (a failure is logged, never the write's), and as a job for existing data.
  Changing a payee clears the link so it is found again.
- **Matching names.** Keys are lower case words without legal forms, numbers or web noise, at most
  four. Same key or alias wins; else one key is the start of the other at a word boundary, the most
  specific first. A merge keeps the merged key as an alias.
- **Privacy.** Merchants are household records, but a member only sees one that has something they
  see: a transaction on an account they see, a bill, a subscription, or a document in their spaces
  (Documents on). Amounts and payments only count accounts they see.
- **Bill matching in one statement.** Candidates are open bills and transactions of the same amount
  and currency not already settling a bill and not unmatched by a member. The QR reference (digits
  only, 6+) wins over the company and date window; each bill takes its best payment, each payment
  its best bill.
- **Category tags.** From the merchant's category, else its payments' most common expense category;
  a receipt's own category seeds a new merchant's. Tags go through `documents::add_auto_tags` (member
  tags and the household limit respected).
- **Who wins on categories.** A member's choice, then their rules (which now also replace a
  company's default), then the company's category, then the AI.
