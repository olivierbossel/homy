## MODIFIED Requirements

### Requirement: Core and apps
The platform SHALL consist of an always-on core (accounts and households, Today, Inbox and scanning,
file storage, AI settings, the assistant, MCP, chat channels and settings) and apps that can be
turned on or off per household: Money, Documents, Calendar, Contacts, Shopping, Photos, Chores
and Todo.

#### Scenario: Catalog
- **WHEN** a member requests `GET /api/apps/catalog`
- **THEN** the response lists the eight apps, none of which requires another

#### Scenario: Former money apps
- **WHEN** a household had Invoices, Subscriptions, Budget and Accounts all turned off
- **THEN** after the upgrade Money is off for it; if any of them was on, Money is on

### Requirement: Apps declare how they show spaces
Each app SHALL declare how it shows several spaces: merged, scoped or none, for the whole app or
for each section. Calendar, Documents, Photos, Contacts, Shopping and Todo SHALL be merged and Chores
none. In Money, the overview and the budget SHALL be scoped; accounts, bills, recurring charges,
goals and companies merged; shared expenses and taxes none.

#### Scenario: Money sections
- **WHEN** a member opens Money → Accounts and then Money → Budget
- **THEN** Accounts lists every account they see, each marked with its space, and Budget shows
  one space with a space selector
