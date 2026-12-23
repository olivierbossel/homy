## Why
Setting up CalDAV by hand (server, user name, app password) is the step where most members give
up. When the Homy app is on a device, it should add the Homy calendars to that device's own
calendar in one or two taps.

## What Changes
- **Apple (iPhone, iPad, Mac)**: Homy makes a configuration profile (`.mobileconfig`) with a
  CalDAV account: server, user name and a new app password. The app opens it through a one-use
  link that lasts 15 minutes. The system then asks the member to install it, which Apple doesn't
  allow an app to skip. The same link works from the web app on a Mac.
- **Android**: a new native plugin `homy-calendar` adds a "Homy" account to the system.
  - A sync adapter keeps CalDAV in step with the system calendar (`CalendarContract`) both ways:
    calendars, events, repeats, changed occurrences and reminders.
  - It syncs periodically, and soon after something changes on the phone. Every Android
    calendar app then shows Homy calendars.
  - The server address and the app password stay in encrypted preferences.
  - Signing out of Homy removes the account.
- **Offer**: when Calendar is on and the device can do it, the Calendar page offers "Add Homy
  calendars to this device" once. The member can dismiss the offer, and can also do this from
  the Sync dialog. Windows, Linux and other browsers show the manual details only.

## Non-goals
Signed profiles; iOS native EventKit sync. iOS handles CalDAV accounts itself once the profile is
installed.

## Impact
- Migration `0052_calendar_profiles`.
- `homy-api`: profile routes.
- `apps/homy/src-tauri`: a new plugin `plugins/homy-calendar`, registered in `src/lib.rs`,
  `Cargo.toml` and the default capability.
- App: a device adapter (`platform/calendar-device.ts`), the Sync dialog and the Calendar page.
