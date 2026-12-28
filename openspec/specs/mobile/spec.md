# mobile Specification

## Purpose
Defines what Homy does on phones: the iOS and Android builds, the phone layout, scanning from the
dock, and backing up and freeing up the phone's photos.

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

### Requirement: Phone backup
The iOS, iPadOS and Android apps SHALL back up the phone's photos and videos to Homy by themselves
once a member turns Phone backup on: the albums or folders the member enabled, by the rules stored
on Homy, sending only what Homy doesn't have (by SHA-256) through resumable uploads, and resuming
interrupted uploads.

#### Scenario: First backup
- **WHEN** a member allows access and turns Phone backup on
- **THEN** the phone registers as a device, the whole library goes to the timeline in the chosen
  space, and the screen shows progress until it is up to date

#### Scenario: Interrupted upload
- **WHEN** the connection drops in the middle of a video
- **THEN** the next run asks Homy where the upload stands and sends the rest

#### Scenario: Turn off and on again
- **WHEN** a member turns backup off and on again on the same phone
- **THEN** the same device is used and nothing already sent is sent again

### Requirement: When phone backup runs
The phone apps SHALL back up when the app opens, when new photos arrive, and in the background as
the system allows, on Wi-Fi only and while charging only when the member asks. "Back up now" SHALL
send on any network.

#### Scenario: Background on Wi-Fi only
- **WHEN** a new photo is taken while the phone is on mobile data with Wi-Fi only on
- **THEN** it waits until the phone is on Wi-Fi (or the member taps Back up now)

### Requirement: Phone backup session
Phone backup's server address, session and device SHALL be kept in the Keychain or encrypted
preferences, and signing out SHALL stop backup on the phone.

#### Scenario: Sign out
- **WHEN** a member signs out on the phone
- **THEN** the phone stops backing up and forgets their session

### Requirement: Phone backup settings
On a phone, Settings → Phone backup SHALL show whether Homy may read the photos, turn backup on or
off, show progress and failures, and let the member choose Wi-Fi only, charging only, videos,
smart sorting (screenshots to a private Screenshots album) and, on iOS, which version of edited
photos to send. For each album or folder of the phone it SHALL show a switch and, when on, the Homy
album (or the timeline), a date pattern and the space, with an example of where photos go.

#### Scenario: An album to Trips by year
- **WHEN** a member turns on the phone's "Lisbon" album, sends it to "Trips" sorted by year in the
  Family space and backs up
- **THEN** a Lisbon photo taken in 2024 is in "Trips › 2024", visible to the family

### Requirement: Free up phone space
On a phone, the member SHALL be able to remove photos from the phone that are safely stored in
Homy, choosing any age or only those older than a month or a year, after confirming in the app; the
system SHALL confirm again. Only the photos the system removed SHALL be forgotten, and every photo
SHALL stay in Homy.

#### Scenario: Free up everything backed up
- **WHEN** a member frees up space for "Any time" and confirms
- **THEN** the backed-up photos leave the phone, the screen says how many, and Homy still has them

### Requirement: Dock with words
The phone's dock SHALL show a short word under each icon, in English and French, without cutting it
on a 360px-wide screen. The camera button, the dock's main action, keeps its icon alone.

#### Scenario: A small phone in French
- **WHEN** a member uses Homy in French on a 360px-wide phone
- **THEN** each word in the dock is fully visible

### Requirement: Phone backup offered once
After the first sign-in on a phone or tablet, the app SHALL offer to turn on Phone backup, and SHALL let the person skip
it. It SHALL offer it once per device.

#### Scenario: Not now
- **WHEN** a person skips the offer
- **THEN** Today opens, and signing in again on this phone doesn't offer it again

### Requirement: Android's home network permission
Where Android keeps apps off the home network until the member allows it (Android 17 and later), the app SHALL ask when it
first needs it: when it looks for servers, when it checks an address at home, and when it opens with a server at home already
saved. It SHALL NOT ask for public addresses or the tunnel. Refused, it SHALL say what to allow and keep the other ways to a
server.

#### Scenario: Refused, then an address
- **WHEN** a member refuses the permission and then enters `192.168.1.20`
- **THEN** the setup had said what to allow, and the system asks again before the address is checked

#### Scenario: A phone that moves to Android 17
- **WHEN** a signed-in member opens the app after the update, with a server at home
- **THEN** the system asks, and Today loads as soon as the member allows it
