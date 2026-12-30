# apps

## MODIFIED Requirements

### Requirement: Core and apps
The platform SHALL consist of an always-on core (accounts and households, Today, Inbox and scanning,
file storage, AI settings, the assistant, MCP, chat channels and settings) and apps that can be
turned on or off per household: Money, Documents, Calendar, Contacts, Shopping, Photos, Chores,
Rewards and Todo.

#### Scenario: Catalog
- **WHEN** a member requests `GET /api/apps/catalog`
- **THEN** the response lists the nine apps, none of which requires another

#### Scenario: Former money apps
- **WHEN** a household had Invoices, Subscriptions, Budget and Accounts all turned off
- **THEN** after the upgrade Money is off for it; if any of them was on, Money is on

## ADDED Requirements

### Requirement: Rewards app
The platform SHALL offer Rewards as an app that the owner turns on or off, and that guests don't have. While it is off, its
routes answer 404, chores and tasks work without showing their rewards, nothing is won, and what was won is kept. Where
Chores was off before the upgrade, Rewards SHALL start off.

#### Scenario: Turning Rewards off
- **WHEN** the owner turns Rewards off
- **THEN** `/api/rewards` answers 404, and a chore that a child does wins nothing
