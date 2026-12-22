# Design

## Dates
- We store an `anchor_date` (the first or any known billing date), never a mutable "next date".
- `next_renewal(anchor, interval, count, today)` returns the first occurrence on or after `today`.
  It steps by calendar months (`chrono::Months`) for month, quarter and year intervals, and by
  days for weeks.
  - Month-end anchors clamp to the last day of shorter months, and every step starts from the
    anchor, not the previous result. A subscription anchored on 31 January therefore renews on
    28 February and then on 31 March.
- The API returns `next_renewal` computed for the client's `today` (query parameter, defaulting to
  UTC today), so overdue states never exist for subscriptions.
- `cancel_by = next_renewal − notice_days`. When that date has already passed, the deadline
  shown is the one before the renewal after next.
- Cancelled and paused subscriptions have no `next_renewal`. An `ends_on` date before the next
  renewal also clears it.

## Money
- `monthly_minor = amount × 12 / (periods per year)`, rounded to the nearest minor unit.
  - Periods per year: 52 for weeks, 12 for months, 4 for quarters, 1 for years, each divided by
    the count.
  - The calculation uses integer maths on `i128`.
- The summary counts only `active` subscriptions.

## Suggestions
- Group open and paid invoices by `lower(trim(payee))`, using the last 18 months of invoices.
- For each group with at least two invoices, look at the median gap between consecutive dates
  (`coalesce(issue_date, due_date, created_at)`) and classify it:
  - 6–8 days → week
  - 26–35 → month
  - 85–95 → quarter
  - 350–380 → year
- The amounts must stay within ±15% of their median.
- A payee is skipped when an active or paused subscription's name matches it: same lowercased
  text, or trigram similarity above 0.5.
- The suggestion returns the payee, the median amount, the currency, the interval and the last date
  as the anchor.

## UI
- The headline figure is the monthly total. The yearly total sits beside it as secondary text,
  because "per month" is how people budget.
- Rows show:
  - name
  - the interval in plain words ("Every month", "Every 3 months")
  - the next renewal as a relative date
  - an amber "Cancel by …" note when the deadline is within 30 days
  - the per-month figure, with the billed amount underneath when the interval is not monthly
- Suggestions sit in a quiet panel under the list: "Looks recurring", with an Add button that opens
  the prefilled sheet.
