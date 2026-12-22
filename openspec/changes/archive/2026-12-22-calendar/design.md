# Design

## Storage
`events` table:
- `starts_at` and `ends_at` (timestamptz), `all_day`, `tz` (IANA)
- `rrule` (the RRULE value, without the `RRULE:` prefix)
- `exdates timestamptz[]`
- `uid` (unique per household; generated for Homy events, kept for imported ones)
- `source` (`homy` or `ics`)

For all-day events, `starts_at` is local midnight in `tz` and `ends_at` is the exclusive end
midnight, matching ICS `DTEND;VALUE=DATE`.

## Expansion
- `rrule::RRuleSet` is built from `DTSTART;TZID=<tz>:<local start>` plus `RRULE:<rule>`, so
  occurrences keep their wall-clock time across DST.
- Each occurrence lasts `ends_at − starts_at`. EXDATEs are removed.
- The query takes `from` and `to` as dates in the client's `tz`. An occurrence is returned when it
  overlaps `[from 00:00, to + 1 day 00:00)`.
- At most 1000 occurrences per event and request.
- Each occurrence carries:
  - `kind` (`event`, `invoice`, `renewal`, `cancel_by`) and `ref_id`
  - `starts_at` and `ends_at` (RFC 3339)
  - for all-day items, `date` and `end_date` (inclusive) as plain days, so clients never shift
    them across time zones

## Money dates
- Open invoices with a `due_date` in the range appear on that day, titled with the payee and the
  amount.
- For active subscriptions, renewal dates within the range are computed with the subscription's
  own date maths: each billing occurrence from the anchor, plus `cancel_by` when it falls in the
  range.

## ICS
A minimal RFC 5545 reader:
- Unfolds lines; reads VEVENT `UID`, `SUMMARY`, `DTSTART` and `DTEND` (`VALUE=DATE`, `TZID=`,
  `Z` UTC or floating), `DURATION` (when there is no DTEND), `LOCATION`, `DESCRIPTION`, `RRULE`,
  `EXDATE`; unescapes text.
- Floating times use the importing client's `tz`. Unknown TZIDs (for example Windows names) fall
  back to that `tz` as well.

The writer folds lines at 75 octets and escapes text. It emits `DTSTART;TZID=`, or
`VALUE=DATE` for all-day events, and adds the money dates as all-day VEVENTs with stable UIDs.

## Feed token
`calendar_feeds(household_id PK, token_hash)`, where the token is a 32-byte random value,
base64url-encoded. Only the hash is stored, like API tokens. Rotating replaces the row.
