## MODIFIED Requirements

### Requirement: Upload approval for children
A child's policy SHALL include whether their uploads to Family need approval, on by default. When on, a
document or photo they put in Family SHALL stay in their own space, marked as waiting, until the owner or
an admin shares it with the Family or keeps it private.

#### Scenario: Waiting upload
- **WHEN** a child with approval on uploads a document to Family
- **THEN** it belongs to the child, is marked waiting, and other adults do not see it

#### Scenario: Guardian decides
- **WHEN** the owner shares it from their Inbox
- **THEN** it is in the Family space and every member sees it
- **AND WHEN** the owner keeps another one private, it stays the child's and is no longer waiting

#### Scenario: Approval off
- **WHEN** the owner turns approval off for a child
- **THEN** the child's Family uploads go straight to Family
