## ADDED Requirements

### Requirement: Invitations by email
An invitation picked up from a member's address SHALL wait in their Inbox, and only theirs, while Calendar is on
and the event isn't over. The member SHALL be able to accept, answer maybe, or decline after a confirmation.
Accept and maybe SHALL add the event to the member's calendar; nothing SHALL be added before. A newer version SHALL
take the place of the one before, and SHALL ask again when the time or the place changed. An older version that
arrives late SHALL be left out. An event that a calendar of the member already has SHALL NOT wait here.

#### Scenario: Accepted
- **WHEN** the member accepts an invitation that came by email
- **THEN** the event is in their calendar and the entry leaves the Inbox

#### Scenario: Another time
- **WHEN** the organizer moves an event the member accepted
- **THEN** it waits again, and the event in the calendar moves once the member accepts

### Requirement: The organizer's cancellation
When the organizer cancels an invitation that waits, it SHALL leave the Inbox. When the event is in the member's
calendar, the Inbox SHALL ask whether to remove it or keep it.

#### Scenario: Cancelled after accepting
- **WHEN** a cancellation arrives for an event the member accepted
- **THEN** the event stays in the calendar until the member chooses to remove it

### Requirement: Telling the organizer
The answer SHALL be sent to the organizer from the invited address when the member has a connected account of that
address that can send mail. Otherwise, and when sending fails, the answer SHALL be kept and the member SHALL be told that
the organizer didn't get it. The member SHALL see which of the two applies before answering.

#### Scenario: An account that only reads
- **WHEN** a member answers an invitation received on an address without an outgoing server
- **THEN** Homy says that it can't tell the organizer
