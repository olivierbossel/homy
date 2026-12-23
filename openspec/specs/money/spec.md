# money Specification

## Purpose
TBD - created by archiving change money-app. Update Purpose after archive.

## Requirements

### Requirement: Money app
The platform SHALL offer Money as one app that holds accounts and transactions, the budget, bills
and recurring charges. Its page SHALL have an overview and one section for each part at
`/money/accounts`, `/money/budget`, `/money/bills` and `/money/recurring`. The former paths
`/invoices`, `/subscriptions`, `/budget` and `/accounts` SHALL redirect to their section, keeping
their query.

#### Scenario: Old link
- **WHEN** a member opens `/invoices?open=<id>`
- **THEN** the app shows `/money/bills` with that bill open

#### Scenario: Overview
- **WHEN** a member opens `/money`
- **THEN** they see the balances of the accounts they can see, what is left to pay, this month's
  spending by category and the next renewals

### Requirement: Money turned off
When Money is off for the household or a member, every Money API route SHALL answer 404, its
assistant tools, Today card and calendar items SHALL disappear, and its pages SHALL say it is off.

#### Scenario: Off for a child
- **WHEN** a member becomes a child
- **THEN** Money is off for them and `GET /api/invoices` answers 404
