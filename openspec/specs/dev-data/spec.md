# dev-data Specification

## Purpose
Gives developers a realistic household to work on, rebuilt from git at any time, with fake outside
services and no contact with real data.

## Requirements

### Requirement: Development dataset in git
The repository SHALL hold a development dataset (`dev/seed`) that `pnpm dev:seed` replays through
the public API into a dedicated database `homy_dev` and data folder `data-dev/`, after dropping both.
It SHALL create the Bossel household:
- Olivier Bossel, owner and installation admin;
- Gisèle and Sébastien Bossel, members;
- Fanny Bossel, a member with a child profile.
Every app SHALL be on, with data in each app and in the Inbox, storages, connected accounts and
channels.

#### Scenario: New computer
- **WHEN** a developer clones the repository, starts Postgres and runs `pnpm dev:seed`
- **THEN** the four accounts sign in with their documented passwords and see the dataset

#### Scenario: Reseed
- **WHEN** `pnpm dev:seed` runs on a computer that was already seeded
- **THEN** changes made in the app since are gone and the data matches the dataset again

### Requirement: Development data stays in development
The dev scripts SHALL only use the `homy_dev` database on a Postgres on this computer, and SHALL
refuse to seed while the dev ports are in use. The dataset SHALL NOT be part of the server, the
app or the Docker image, and e2e tests SHALL NOT use it. Every mail the dev server sends SHALL go
to the fake SMTP server.

#### Scenario: Remote database
- **WHEN** `DATABASE_URL` points to a Postgres on another host
- **THEN** `pnpm dev:seed` refuses to run and changes nothing

#### Scenario: Invitation to a real-looking address
- **WHEN** a dev account invites a guest to an event
- **THEN** the invitation is in the fake outbox and no mail leaves the computer

### Requirement: Configurable password minimum
Registration SHALL refuse passwords shorter than `HOMY_MIN_PASSWORD_LENGTH` characters (default 10).
A value under 4 SHALL be refused as a setting. The dev server SHALL set it to 4.

#### Scenario: Default
- **WHEN** the setting is not set and someone registers with a 9-character password
- **THEN** the server answers 400

#### Scenario: Lowered for development
- **WHEN** the setting is 4 and someone registers with `f4nny`
- **THEN** the account is created

### Requirement: Dates relative to the seed day
Dates in the dataset SHALL be relative to the day it was seeded, in Europe/Zurich, and the dev
server SHALL keep that day across restarts.

#### Scenario: Seeded today
- **WHEN** the dataset is seeded
- **THEN** Gisèle's dentist appointment is 6 days later and the Commune de Pully invoice is due in 10 days

### Requirement: Fake services for development
`pnpm server` SHALL run the API with fake IMAP, SMTP, Telegram Bot API and WhatsApp bridge
services (the ones e2e uses). The mailboxes SHALL be filled from the dataset, and the SMTP outbox
SHALL be readable at `/mail` on the fakes' HTTP port.

#### Scenario: Mail monitors
- **WHEN** the dataset is seeded
- **THEN** Olivier's mailbox has been checked and his Swisscom and Groupe Mutuel bills are in his Inbox

### Requirement: Simulated devices
In development, the web app SHALL offer the owner a Dev button that opens simulated WhatsApp,
Telegram and mail devices acting for the signed-in member. Messages and files sent from a chat
device SHALL reach Homy the way the real channel delivers them, and Homy's messages SHALL show in
the device. The mail device SHALL show the mail Homy sent to the member and deliver mail to their
fake mailbox. A device whose channel is not set up, or whose chat is not linked, SHALL offer to
do it.

#### Scenario: Ask the agent on WhatsApp
- **WHEN** a member with a linked chat sends a message from the WhatsApp device
- **THEN** the agent's answer shows in the device

#### Scenario: Send a photo
- **WHEN** a member sends a photo from the Telegram device
- **THEN** it is in their Inbox

#### Scenario: Chat not linked
- **WHEN** a member opens a device for a channel they have not linked and chooses to link it
- **THEN** a link code is sent from the chat and the device can be used

### Requirement: Open the app as a member
In development, the owner SHALL be able to open a new tab signed in as any member of the
household, guests included. That tab SHALL see and do what the member can, SHALL name the
simulated member, and SHALL stay that member after a reload. The owner's tab SHALL keep its
session, language and theme.

#### Scenario: Open as a child
- **WHEN** the owner opens a tab as Fanny
- **THEN** the tab shows Fanny's Homy in French, and the owner's tab is still the owner's in English

### Requirement: Development tools stay in development
The development tools SHALL NOT be part of a built app or of the Homy server. Their API SHALL
listen on loopback only and SHALL refuse requests from any page other than the development app.

#### Scenario: Built app
- **WHEN** the app is built
- **THEN** the output holds none of the development tools

#### Scenario: Another website
- **WHEN** a page from another origin asks the development API for a session
- **THEN** it answers 403

### Requirement: Members side by side
In development, the owner SHALL be able to open a page showing several household members next to
each other, each signed in on their own with their own simulated devices.

#### Scenario: Watch another member
- **WHEN** Olivier and Gisèle are side by side and Olivier adds a Family shopping item
- **THEN** Gisèle's side shows it once her shopping list is opened

### Requirement: Snapshots of the development data
The development tools SHALL save the development database and files under a name, list and delete
snapshots, and restore one. `pnpm dev:seed` SHALL save the fresh dataset as "seeded" and SHALL keep
the other snapshots. A restore SHALL bring back the fake services' state too, and SHALL keep the
person who asked signed in. Only databases named after the development database SHALL be touched.

#### Scenario: Go back to the fresh dataset
- **WHEN** the owner deletes data and restores "seeded"
- **THEN** the data is back without running `pnpm dev:seed`

#### Scenario: A snapshot this version can't open
- **WHEN** a restored snapshot comes from a newer version and the API doesn't start on it
- **THEN** the tools say so, and another snapshot can still be restored

### Requirement: Run now and outages
The development tools SHALL send the member's digest, check their mail, and send a test reminder on
demand. They SHALL simulate Telegram or WhatsApp being down for the household, its WhatsApp phone
being unlinked, and the member's mailbox or incoming mail being refused. Outages SHALL show on the
Dev button and end when the development server stops.

#### Scenario: Telegram down
- **WHEN** Telegram is down for the household and a member writes to the agent
- **THEN** no answer comes until Telegram is back

### Requirement: Years of photos
The development dataset SHALL hold a few hundred different photos over four years, with places, in the
members' own Spaces and in Family, trips having an album. They SHALL NOT be in git: the seed SHALL download
them once and keep them for the next seeds. When some can't be downloaded, the seed SHALL say so and go on.

#### Scenario: A long timeline
- **WHEN** Olivier opens Photos on fresh development data
- **THEN** the timeline goes back about four years, and Duplicates doesn't fill up with them

#### Scenario: No network
- **WHEN** `pnpm dev:seed` runs without a network on a computer that never seeded
- **THEN** it warns that the library photos are missing, and everything else is there

### Requirement: Demo family
The development data SHALL include an invented English-speaking family, for public screenshots, in a database, folder and port of its own.

#### Scenario: Seeding the demo family
- **WHEN** a developer runs `pnpm dev:seed` with `HOMY_DEV_DATASET=demo`
- **THEN** the demo family is rebuilt and the usual development data is untouched
