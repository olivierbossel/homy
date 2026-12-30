# apps Specification

## Purpose
Defines what belongs to Homy's always-on core and what is an app a household turns on or off, and
how apps are hidden, configured, kept independent and tied to spaces.

## Requirements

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
An app SHALL be able to store settings for the whole household and for each member, as one
document per household, app and optional member, read with defaults for anything missing or
unreadable and validated before it is saved.

#### Scenario: Missing setting
- **WHEN** an app reads settings that were saved before a new setting existed
- **THEN** the new setting has its default value

### Requirement: App settings pages
An app MAY offer a household settings component, shown in Household settings to the owner and
admins while the app is on. It MAY also offer a personal preferences component, shown in Settings
to every member. The app's gear SHALL open the member's preferences in a drawer over the app, and
each of the two SHALL link to the other when the member may open it.

#### Scenario: Link from Settings → Apps
- **WHEN** the owner opens Household settings → Apps and Photos is on
- **THEN** a "Photos settings" link opens Household settings → Photos

#### Scenario: The gear opens my preferences
- **WHEN** the owner uses the gear in Photos
- **THEN** a drawer opens beside Photos with their own preferences and a link to the household's
  Photos settings page; a plain member gets no such link

### Requirement: Apps stand alone
No app SHALL require another. Links between apps SHALL only show when both apps are on, and an app id
the server no longer knows SHALL be rejected when the owner saves the household's apps.

#### Scenario: Unknown app
- **WHEN** the owner saves a set with `accounts` in it
- **THEN** the server answers 400

### Requirement: Apps declare how they show spaces
Each app SHALL declare how it shows several spaces: merged, scoped or none, for the whole app or
for each section. Calendar, Documents, Photos, Contacts, Shopping and Todo SHALL be merged and Chores
none. In Money, the overview and the budget SHALL be scoped; accounts, bills, recurring charges,
goals and companies merged; shared expenses and taxes none.

#### Scenario: Money sections
- **WHEN** a member opens Money → Accounts and then Money → Budget
- **THEN** Accounts lists every account they see, each marked with its space, and Budget shows
  one space with a space selector

### Requirement: Rewards app
The platform SHALL offer Rewards as an app that the owner turns on or off, and that guests don't have. While it is off, its
routes answer 404, chores and tasks work without showing their rewards, nothing is won, and what was won is kept. Where
Chores was off before the upgrade, Rewards SHALL start off.

#### Scenario: Turning Rewards off
- **WHEN** the owner turns Rewards off
- **THEN** `/api/rewards` answers 404, and a chore that a child does wins nothing
