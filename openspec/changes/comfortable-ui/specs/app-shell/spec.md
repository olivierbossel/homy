## ADDED Requirements

### Requirement: Comfortable controls
Every control SHALL be at least 40px in both directions with a mouse and 44px on touch screens,
counting its hit area; a control inside a chip or a field SHALL be at least 32px, and 40px on touch
screens. Links within a sentence follow the text. Normal text SHALL be 16px and hints 14px. This
applies to every page, menu, window, side sheet and settings page.

#### Scenario: On a phone
- **WHEN** a member opens any module, menu or window on a phone
- **THEN** every button, field and row is at least 44px high

### Requirement: Main action first
A page's header SHALL show its main action in words. Import, export, sync, settings and other rarer
actions SHALL be in one Options ("…") menu in the header, reachable with the mouse, touch and the
keyboard. No action SHALL be reachable only by right click, long press, double click or a shortcut.

#### Scenario: Contacts
- **WHEN** a member opens Contacts
- **THEN** New contact is a button, and Import, Export and Sync are in Options

### Requirement: Profile menu
The profile menu SHALL show the member's name and email, then Settings, the installation (for its
administrators) and, set apart, Sign out.

#### Scenario: Who is signed in
- **WHEN** a member opens the profile menu
- **THEN** their name and email are at the top and Sign out is last
