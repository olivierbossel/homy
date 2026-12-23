## MODIFIED Requirements

### Requirement: Core and apps
The platform SHALL consist of an always-on core (accounts and households, Today, Inbox and scanning,
file storage, AI settings, the assistant, MCP, chat channels and settings) and apps that can be
turned on or off per household: Money, Documents, Calendar, Contacts, Shopping, Photos and Chores.

#### Scenario: Catalog
- **WHEN** a member requests `GET /api/apps/catalog`
- **THEN** the response lists the seven apps, none of which requires another

#### Scenario: Former money apps
- **WHEN** a household had Invoices, Subscriptions, Budget and Accounts all turned off
- **THEN** after the upgrade Money is off for it; if any of them was on, Money is on

## ADDED Requirements

### Requirement: Apps stand alone
No app SHALL require another. Links between apps SHALL only show when both apps are on, and an app id
the server no longer knows SHALL be rejected when the owner saves the household's apps.

#### Scenario: Unknown app
- **WHEN** the owner saves a set with `accounts` in it
- **THEN** the server answers 400

## REMOVED Requirements

### Requirement: App dependencies
**Reason**: Budget and Accounts are now parts of Money; no app requires another.
**Migration**: See "Apps stand alone".
