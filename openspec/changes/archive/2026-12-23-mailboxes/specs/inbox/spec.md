## ADDED Requirements

### Requirement: Files from email
Attachments of messages picked up from a member's email address SHALL become inbox items with
source `email`, owned by that member, with a note naming the sender and subject, and SHALL be read
and filed like any other inbox item.

#### Scenario: A bill by email
- **WHEN** a monitored message with `facture.pdf` arrives
- **THEN** an inbox item `facture.pdf` with source `email` is processed in the member's inbox
