# Design

## Storage
`contacts` table:
- `kind` (`person` or `organization`), `name`, `organization`
- `emails TEXT[]`, `phones TEXT[]`, `address`, `birthday DATE`, `notes`, `tags TEXT[]`
- `favorite`, and `uid` (unique per household)

A trigram index on `name` serves search.

## Activity
Records are linked by matching terms; nothing is stored.
- The terms are the contact's name and, if set, its organisation.
- A record matches when its text contains a term as a case-insensitive substring of at least
  3 characters:
  - invoices: payee
  - subscriptions: name
  - documents: title, or the first 2000 characters of extracted text
  - events: title or location; only events starting from today
- Each list is limited to 20 items, newest first. Upcoming events come in chronological order.

## Birthdays on the calendar
For each contact with a birthday, the day in each year of the range becomes an all-day
`birthday` item. A 29 February birthday falls on 28 February in non-leap years. The title is the
contact's name. The age, when the year is known and not 1604 (Apple's "no year" marker), is
returned in a new `age` field of the calendar item.

## vCard
The reader:
- unfolds lines and reads `FN`, `N` (when `FN` is missing), `ORG`, `EMAIL`, `TEL`, `ADR`, `BDAY`,
  `NOTE`, `CATEGORIES`, `UID`, and `KIND`/`X-ABShowAs:COMPANY`
- accepts `BDAY` as `YYYY-MM-DD`, `YYYYMMDD` or `--MMDD`; with no year, the birthday is stored
  with the year 1604
- ignores `PHOTO` and other lines it does not know

The writer emits vCard 3.0 with escaping and folding.
