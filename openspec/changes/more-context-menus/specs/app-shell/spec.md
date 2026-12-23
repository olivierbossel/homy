## ADDED Requirements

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
