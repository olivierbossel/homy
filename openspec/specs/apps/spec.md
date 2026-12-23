# apps Specification

## Purpose
TBD - created by archiving change household-apps. Update Purpose after archive.

## Requirements

### Requirement: Core and apps
The platform SHALL consist of an always-on core (accounts and households, Today, Inbox and scanning,
file storage, AI settings, the assistant, MCP, chat channels and settings) and eight apps that can be
turned on or off per household: Calendar, Documents, Contacts, Shopping, Budget, Subscriptions,
Invoices and Accounts.

#### Scenario: Catalog
- **WHEN** a member requests `GET /api/apps/catalog`
- **THEN** the response lists the eight apps with the apps each one requires

### Requirement: Disabled apps are hidden and kept
When an app is turned off for a household, its API endpoints SHALL answer 404 for that household,
and it SHALL disappear from navigation, Today, the palette, the assistant, MCP and chat channels.
Its data SHALL be kept and SHALL be available again when the app is turned back on.

#### Scenario: Turn Shopping off and on
- **WHEN** the owner turns Shopping off and a member requests `/api/shopping/lists`
- **THEN** the server answers 404
- **WHEN** the owner turns Shopping back on
- **THEN** the lists and items are as they were

#### Scenario: Open a disabled app by URL
- **WHEN** a member opens `/shopping` while Shopping is off
- **THEN** the app says Shopping is turned off; the owner gets a link to Settings → Apps

### Requirement: App dependencies
Budget SHALL require Accounts. Links between other apps SHALL only show when both apps are on.

#### Scenario: Budget without Accounts
- **WHEN** the owner saves a set with Budget on and Accounts off
- **THEN** the server answers 400

#### Scenario: Turning Accounts off in the app
- **WHEN** the owner turns Accounts off in Settings → Apps
- **THEN** Budget is turned off too, with a note saying why

### Requirement: Photos app
Photos SHALL be an app of the registry: turned off for the household or a member, its routes
answer 404, its tool and Today card disappear, and the inbox no longer files to it.

#### Scenario: Turned off
- **WHEN** the owner turns Photos off
- **THEN** `GET /photos` answers 404

### Requirement: Chores app
The platform SHALL offer Chores as a tenth app that the owner turns on or off; when off its
routes answer 404, its assistant tool and Today pill disappear, and its data is kept.

#### Scenario: Turning Chores off
- **WHEN** the owner turns Chores off
- **THEN** `/api/chores` answers 404 and Chores leaves the navigation

### Requirement: App settings
An app SHALL be able to store settings for the whole household and for each member, as one document
per household, app and optional member, read with defaults for anything missing or unreadable and
validated before it is saved. An app MAY offer a settings component that Settings → Apps links to
while the app is on.

#### Scenario: Missing setting
- **WHEN** an app reads settings that were saved before a new setting existed
- **THEN** the new setting has its default value

#### Scenario: Link from Settings → Apps
- **WHEN** the owner opens Settings → Apps and Photos is on
- **THEN** a "Photos settings" link opens the settings in the Photos app
