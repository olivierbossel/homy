# app-shell Specification

## Purpose
Defines the Homy app experience shared by every module: connecting to a self-hosted server,
signing in, navigating, and managing household settings.

## Requirements

### Requirement: Server connection
The app SHALL ask for the household's server address when none is configured, SHALL verify it
through the health endpoint before saving it, and SHALL show a clear message when no Homy server
answers.

#### Scenario: Unreachable server
- **WHEN** a person enters an address where no Homy server answers
- **THEN** the app shows "Can't reach a Homy server at this address." and does not save it

### Requirement: Authentication screens
The app SHALL provide sign-in and account creation (with optional invite code), validate input
before sending it, show server errors in plain language, and keep people signed in across
restarts until they sign out or the session is rejected.

#### Scenario: Session rejected
- **WHEN** the server answers 401 to any request
- **THEN** the app clears the session and shows the sign-in screen

### Requirement: Navigation shell
Signed-in people SHALL see every module in a navigation panel on wide screens and the most used
modules in a bottom dock on narrow screens, with the current module marked. An "Ask Homy" bar and
a ⌘K/Ctrl+K palette SHALL be available on every screen.

#### Scenario: Keyboard palette
- **WHEN** a signed-in person presses ⌘K or Ctrl+K
- **THEN** a palette opens that can jump to any module or Settings

### Requirement: Today screen
The home screen SHALL greet the person, show the date, and present "To pay", "To review" and
"Today" sections. Each section explains what will appear there when it is empty.

#### Scenario: Empty household
- **WHEN** a new household opens Today
- **THEN** each section shows a short explanation instead of a blank area

### Requirement: Household settings
Settings SHALL let owners and admins edit the household name and currency, list members, invite
people with a copyable single-use code, and remove members. Every person SHALL be able to create,
copy once, and revoke agent/API tokens, and choose language (English, French) and theme (light,
dark, system).

#### Scenario: Token shown once
- **WHEN** a person creates an API token
- **THEN** the secret is shown with a copy button and is not shown again in the token list

### Requirement: Household switching
People who belong to several households SHALL be able to switch the active household, and all
data SHALL reload for the chosen household.

#### Scenario: Switch
- **WHEN** a person picks another household in the switcher
- **THEN** later requests carry that household and the screens refresh

### Requirement: Shell follows enabled apps
The navigation, mobile dock, "More" sheet, command palette and Today SHALL only show enabled apps.
Settings SHALL have an Apps tab: editable for the owner, read-only for other members.

#### Scenario: Owner turns Budget off
- **WHEN** the owner turns Budget off in Settings → Apps
- **THEN** Budget leaves the navigation, the palette and Today without reloading the app

### Requirement: Item context menus
Every item a member acts on SHALL open a menu of its actions by right click on desktop and by a
long press on touch screens, and the same actions SHALL stay reachable without it (the item's own
buttons, or a "…" button) for keyboard and screen-reader users. A long press SHALL NOT also open the
item. Actions a member may not take SHALL not be offered.

#### Scenario: Remove a shopping item by right click
- **WHEN** a member right-clicks a shopping item and picks Remove
- **THEN** the item leaves the list

#### Scenario: Long press on a phone
- **WHEN** a member holds a finger on a shopping item
- **THEN** its menu opens and the item does not open

#### Scenario: Keyboard path
- **WHEN** a member uses the item's "…" button
- **THEN** the same actions are offered

#### Scenario: Only allowed actions
- **WHEN** a member who is not owner or admin opens a photo's menu
- **THEN** Compress is not offered

### Requirement: Settings lists have context menus
Members, phones, storages and failed background jobs in Settings SHALL open a context menu with the
actions of their buttons, and a row with no action for the member SHALL open none.

#### Scenario: Remove a member from the menu
- **WHEN** the owner right-clicks another member and picks Remove
- **THEN** the member is removed, and right-clicking the owner's own row opens no menu

#### Scenario: Forget a phone and remove a storage
- **WHEN** the owner right-clicks a phone and picks Forget, or a storage and picks Remove
- **THEN** the same confirmation as the button asks first, then the phone is forgotten or the
  storage removed

#### Scenario: Act on a failed job
- **WHEN** the owner right-clicks a failed job
- **THEN** the menu offers Retry, Copy the error and Dismiss, and Dismiss clears the failure
