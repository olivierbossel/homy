## ADDED Requirements

### Requirement: Device setup
The app SHALL add the member's Homy calendars to the device's own calendar when the device
supports it: an Apple configuration profile on iOS, iPadOS and macOS, and a system account with
two-way sync on Android.

#### Scenario: Apple profile
- **WHEN** a member asks to add Homy calendars on an Apple device
- **THEN** Homy opens a one-use link to a `.mobileconfig` with a CalDAV account for their email
  and a new app password, valid for 15 minutes

#### Scenario: Profile link used twice
- **WHEN** the profile link is opened a second time, or after it expired
- **THEN** it answers 404 and creates no app password

#### Scenario: Android account
- **WHEN** a member adds Homy calendars on Android
- **THEN** a "Homy" account appears in the system with their calendars, and edits made in any
  calendar app sync back to Homy

#### Scenario: Sign out
- **WHEN** the member signs out of the app on Android
- **THEN** the Homy account and its calendars are removed from the phone

### Requirement: Device setup offer
When Calendar is on and the device can add calendars, the Calendar page SHALL offer it once. The
member SHALL be able to dismiss the offer, and the Sync dialog SHALL always offer it.

#### Scenario: Dismiss
- **WHEN** the member dismisses the offer
- **THEN** it doesn't come back on that device
