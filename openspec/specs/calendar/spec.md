# calendar Specification

## Purpose
TBD - created by archiving change calendar. Update Purpose after archive.

## Requirements

### Requirement: Events and recurrence
Members SHALL create, edit and delete events with a time zone, an optional all-day flag, and an
optional RFC 5545 recurrence rule. The server SHALL expand recurring events within a requested
range, keep their local time across DST changes, and honour skipped occurrences.

#### Scenario: Weekly across DST
- **WHEN** an event recurs weekly on Fridays at 17:00 Europe/Zurich from 2026-10-16
- **THEN** the occurrences on 2026-10-23 and 2026-10-30 both start at 17:00 local time

#### Scenario: Skip one occurrence
- **WHEN** a member skips the 2026-10-23 occurrence
- **THEN** the range no longer contains it, and the other occurrences remain

### Requirement: Money dates on the calendar
The calendar range SHALL include open invoice due dates and active subscription renewals and
cancel-by deadlines as all-day items linked to their records.

#### Scenario: Bill due
- **WHEN** an open invoice from Swisscom is due on 2026-12-31
- **THEN** the range containing that day has an `invoice` item on 2026-12-31 that references it

### Requirement: ICS import and private feed
The server SHALL import ICS files, upserting events by UID. It SHALL publish a private ICS feed
reachable with a secret token, which members can rotate or revoke.

#### Scenario: Re-import updates
- **WHEN** the same ICS file is imported twice, the second time with a changed SUMMARY
- **THEN** the event count is unchanged and the title is updated

#### Scenario: Feed access
- **WHEN** the feed URL is fetched with the current token
- **THEN** it returns `text/calendar` with the household's events
- **AND** after rotation, the old token returns 404

### Requirement: Calendar feeds follow enabled apps
The calendar range and the private ICS feed SHALL include bill due dates only when Invoices is on,
subscription renewals only when Subscriptions is on, and birthdays only when Contacts is on.

#### Scenario: Invoices off
- **WHEN** Invoices is off and a member opens the calendar
- **THEN** no bill due dates are shown

### Requirement: Private events and per-member feeds
Events SHALL be created in the Family space unless the member picks their own space. Each member
SHALL have their own private calendar feed, containing their own events and Family events for the
apps they have on.

#### Scenario: Feeds differ per member
- **WHEN** two members each have a private event and a Family event exists
- **THEN** each member's feed contains their own private event and the Family event, and not the other member's
