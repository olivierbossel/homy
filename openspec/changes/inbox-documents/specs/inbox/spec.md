## ADDED Requirements

### Requirement: Confidence of a document
Each document read SHALL have a confidence from 0 to 100, shown in the list and in its preview: the
reader's own, lowered by each part it didn't find (type, title, date, sender, tags), which the preview
SHALL name. A bill without its amount or payee SHALL have at most 50, and a QR-bill at least 95.

#### Scenario: No date
- **WHEN** a contract is read with a confidence of 92% and no date is found
- **THEN** its confidence is 82, and the preview says that the date wasn't found

### Requirement: Accept, edit or reject
Members SHALL accept or reject a document from the list, its preview, its context menu and its edit
window. Editing SHALL keep the title, type, date, tags, folder, space, place and payment details for when it
is accepted. Accepted without a place, a bill whose amount and payee are known SHALL go to the bills to
pay, a photo to Photos, anything else to Documents. Rejecting SHALL ask first, then delete the item and
its file for good.

#### Scenario: Accept from the list after an edit
- **WHEN** a member changes the title of a document, saves, then accepts it from the list
- **THEN** a document with the new title is in Documents, and the entry leaves the Inbox

#### Scenario: Reject
- **WHEN** a member rejects a document and confirms
- **THEN** the item and its file are deleted

### Requirement: One list of what waits
The Inbox SHALL list, the latest first, the member's documents and the invitations to events they haven't
answered, each with its own answers. A click SHALL open a preview beside the list, or in a drawer where
there is no room. Members SHALL be able to show one kind only.

#### Scenario: An invitation
- **WHEN** a member is invited to an event and accepts it in the Inbox
- **THEN** the organizer sees their answer, and the invitation leaves the Inbox and the calendar's list

### Requirement: What Homy accepted is told
Documents accepted by themselves SHALL stay listed in the Inbox for 7 days, apart from what waits, with a
way to open what they became.

#### Scenario: Accepted at night
- **WHEN** a document above the member's threshold arrives by email
- **THEN** the Inbox lists it under "Accepted by Homy" and nothing waits

### Requirement: Accepted from a chosen confidence
Every document SHALL wait for the member until they choose from which confidence (1 to 100) their documents
are accepted without them. From then on, a document of theirs with at least that confidence SHALL be
accepted by itself, bills included. A bill without its amount or payee, and what was read without AI,
SHALL always wait.

#### Scenario: Nothing chosen
- **WHEN** a contract with a confidence of 99 arrives and the member chose no threshold
- **THEN** it waits in their Inbox

#### Scenario: Above the threshold
- **WHEN** the member accepts from 90 and a contract with a confidence of 92 arrives
- **THEN** it is in Documents without waiting

#### Scenario: Another member's threshold
- **WHEN** the owner accepts from 50 and a document of another member, who chose nothing, arrives
- **THEN** it waits in that member's Inbox

## MODIFIED Requirements

### Requirement: Photos from the inbox
The reader SHALL classify a personal photograph as kind `photo`. When Photos is on, a JPEG, PNG or
WebP read as a photo with at least the sender's chosen confidence SHALL be filed to Photos in the sender's
default space; review SHALL offer filing any such image to Photos in a chosen space. Other files
SHALL be refused as photos.

#### Scenario: A photo sent from Telegram
- **WHEN** a member sends a beach photo to the household bot and the reader's confidence is above their threshold
- **THEN** it is filed to Photos and the chat reply says it was saved to Homy's photos

### Requirement: Filing follows enabled apps
The inbox SHALL file bills into Invoices when it is on, otherwise as a document when
Documents is on, otherwise keep the item for review with nowhere to file it.

#### Scenario: Scan a bill with Invoices off
- **WHEN** Invoices is off, Documents is on, and a bill photo is filed
- **THEN** it becomes a document and no bill is created

## REMOVED Requirements

### Requirement: Filing what Homy is sure of
**Reason**: replaced by "Accepted from a chosen confidence".
**Migration**: nothing is accepted by itself until the member chooses a confidence in the Inbox's options.

### Requirement: Review and file
**Reason**: replaced by "Accept, edit or reject".
**Migration**: `POST /inbox/{id}/file` works as before, and without a target the item goes where it belongs.
