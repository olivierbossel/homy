# Proposal

## Why

Streaming services, insurance, phone plans and memberships quietly add up. Households often don't
know what they pay each month or when a contract can still be cancelled. Homy should list every
recurring charge, show its true monthly cost, warn before renewals and notice deadlines, and spot
subscriptions nobody entered by finding repeated bills.

## What Changes

- **Subscriptions table:**
  - name, `amount_minor` and currency
  - billing interval (`week`, `month`, `quarter`, `year`) with a count (for example "every 2 months")
  - first billing date (the anchor that next renewals are computed from)
  - optional category, website and notes
  - status: `active`, `paused` or `cancelled`
  - optional notice period in days, from which a "cancel by" date is derived
  - optional end date
- **Endpoints:**
  - list, create, get, update and delete
  - a `summary`: monthly and yearly totals per currency, the next renewals and cancellation
    deadlines in the next 30 days
  - `suggestions`: payees with at least two bills of similar amounts at a regular interval that
    are not tracked yet
- **App:**
  - a Subscriptions module with the monthly total, a list sorted by next renewal, a detail and edit
    sheet, and the "Looks recurring" suggestions with one-click adding
  - the Today subtitle counts cancellation deadlines that fall this week

## Capabilities

### New Capabilities
- `subscriptions`: recurring charges, renewal dates, notice deadlines, and detection from bills.

## Non-goals

- Detection from bank transactions (added with `accounts-transactions`).
- Cancelling on the user's behalf.
