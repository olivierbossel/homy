## MODIFIED Requirements

### Requirement: One list of what waits
The Inbox SHALL list, the latest first, everything that waits for the member's answer, each with its own
answers: their documents, the invitations to events they haven't answered, and, only for who may answer and
while the app is on:
- documents, photos and links that a child they supervise asks to share (share, keep private);
- chores a child ticked (approve, reject);
- photos visitors sent to an album, one entry per album and visitor (accept, decline);
- what a document they just added could give another app, and payments of the same amount that came back at least three times and that no subscription follows
  (add, ignore).

An answer given in the app itself SHALL take the entry out of the Inbox, and the other way round. A click
SHALL open a preview beside the list, or in a drawer where there is no room. Members SHALL be able to show one
kind only. Refusing or ignoring SHALL ask first.

#### Scenario: An invitation
- **WHEN** a member is invited to an event and accepts it in the Inbox
- **THEN** the organizer sees their answer, and the invitation leaves the Inbox and the calendar's list

#### Scenario: A chore a child ticked
- **WHEN** a child ticks a chore with a reward and a parent approves it in the Inbox
- **THEN** the reward is paid and the chore waits nowhere

#### Scenario: Who isn't asked
- **WHEN** a child asks for a link to a calendar
- **THEN** it waits in their guardian's Inbox, and not in another member's

#### Scenario: Several photos from one visitor
- **WHEN** a visitor sends 12 photos to an album
- **THEN** who can edit the album has one entry, which accepts them all or, in its preview, one by one

#### Scenario: An ignored payment
- **WHEN** a member ignores a suggested subscription
- **THEN** that payee isn't suggested to them again, and other members still see it

#### Scenario: Documents already there
- **WHEN** a document added a month ago is read again
- **THEN** its suggestions stay with the document and don't come to the Inbox
