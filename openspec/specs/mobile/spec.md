# mobile Specification

## Purpose
TBD - created by archiving change mobile. Update Purpose after archive.

## Requirements

### Requirement: Scan to inbox from the dock
On phones the dock SHALL offer a camera button that sends the captured or picked files to the
inbox and confirms with a link to it.

#### Scenario: Photograph a bill
- **WHEN** a member taps the camera button and takes a photo
- **THEN** the photo is uploaded to the inbox and a toast offers to open the inbox

### Requirement: Mobile builds
The app SHALL include iOS and Android projects that build with the documented toolchains.

#### Scenario: Run on a phone
- **WHEN** a developer follows the mobile guide and runs `pnpm ios:dev` or `pnpm android:dev`
- **THEN** the app starts on the device and asks for the Homy server address

### Requirement: Phone layout
Screens SHALL fit a 360px-wide viewport without horizontal scrolling, keep content clear of the
notch and home indicator, and not trigger zoom when a field is focused on iOS.

#### Scenario: Narrow phone
- **WHEN** any module is opened at 360×740
- **THEN** the page has no horizontal overflow
