## ADDED Requirements

### Requirement: Finding items from the palette
Typing in the command palette SHALL also find what the member can see in the apps that are on and in Files, whatever case
and accents in names, in the selected spaces: at most five items for each app, in a fixed order, with a way to see the
others. Choosing one SHALL open it. An app that can't answer SHALL say so without holding back the others. Results that come late
SHALL NOT move the row the member chose. What is typed SHALL NOT be written to the logs.

#### Scenario: One search for everything
- **WHEN** a member types "zermatt" and has a contact, an event and a bill with that name
- **THEN** the palette lists each under its app, and Enter on the bill opens it

#### Scenario: Another member's items
- **WHEN** a member types the name of a contact that is private to someone else
- **THEN** it is not found

#### Scenario: An app that fails
- **WHEN** Contacts can't answer
- **THEN** the palette says so under Contacts and shows what the other apps found

### Requirement: Looking in one place
In the palette, `@` typed first SHALL look in Contacts only, `#` in Photos and `>` in the commands, and Tab on an app SHALL look in
that app only. The palette SHALL show where it looks, and Backspace in the empty field SHALL look everywhere again.

#### Scenario: Tab on an app
- **WHEN** a member types "money", presses Tab and types "zermatt"
- **THEN** only Money answers

### Requirement: Recent and favourite items
Before the member types, the palette SHALL list the items they opened lately and their favourite contacts and files, of the
apps that are on and the spaces selected. Recent items SHALL stay on the device, for each member and household, and be erased at
sign-out. One that is gone SHALL be said so and forgotten.

#### Scenario: Back to a bill
- **WHEN** a member opened a bill and opens the palette on another page
- **THEN** the bill is under "Opened lately"

#### Scenario: Sign-out
- **WHEN** the member signs out
- **THEN** the device keeps no recent item
