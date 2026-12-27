## ADDED Requirements

### Requirement: My settings open beside the app
A link from an app to a section of the member's own settings SHALL open it in a drawer on the right,
without dimming or leaving the app, which SHALL show each change as it is saved. The address SHALL be
the section's own, and closing the drawer, or going back, SHALL return to the app as it was. From
the menu or by its address, a section SHALL open on the Settings page.

#### Scenario: Seeing what a setting does
- **WHEN** a member opens the gear in Documents and turns off the folder tree
- **THEN** the tree disappears behind the drawer, which stays open

#### Scenario: Back
- **WHEN** the drawer is open and the member goes back
- **THEN** it closes and the app is still there

#### Scenario: From a Calendar dialog
- **WHEN** a member follows "Connect an account" from the New calendar dialog
- **THEN** Connected accounts opens in the drawer, and closing it returns to the dialog
