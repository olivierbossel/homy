## MODIFIED Requirements

### Requirement: Taking a phone asset
A complete upload sent as a phone asset SHALL become a photo or video filed by its folder's
rule, or a Live Photo's video joined to the still sent before it. With smart sorting on, a
screenshot SHALL go to the member's private Screenshots album and a photo of a document or a
receipt to the Inbox; with it off, both SHALL be photos like any other. With smart sorting on, a
phone photo sent in the last 24 hours that photo analysis finds to be a document or a receipt SHALL
also move to the Inbox, noting the device it came from.

#### Scenario: Live Photo
- **WHEN** the phone sends a still, then its video with `version` `motion` and `motion_of` the
  still's local id
- **THEN** the photo becomes a Live Photo

#### Scenario: Receipt to the Inbox
- **WHEN** smart sorting is on and the phone sends a photo it flags as a document
- **THEN** an Inbox item is made from it and no photo

#### Scenario: Analysis finds a receipt
- **WHEN** smart sorting is on and analysis finds a phone photo to be a receipt
- **THEN** the photo becomes an Inbox item and the device's asset map points to no photo
