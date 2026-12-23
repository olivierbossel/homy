## ADDED Requirements

### Requirement: Albums of pages from Telegram
Photos sent together on Telegram (one `media_group_id`) SHALL be handled as one message with
one reply. When Documents is on, the sender scans chat photos, and a page outline is found in
every photo, they SHALL become one scanned PDF in the inbox, with a page per photo. Otherwise each
photo SHALL become its own inbox item. The album's caption SHALL be the note.

#### Scenario: A three-page lease
- **WHEN** a linked member sends three photos of a lease's pages as one album, captioned "Bail"
- **THEN** one inbox item is created: a three-page scanned PDF with the note "Telegram · <name>: Bail"
- **AND** the chat gets one "reading" reply

#### Scenario: Holiday photos
- **WHEN** a linked member sends an album of photos without a page in them
- **THEN** each photo becomes its own inbox item
