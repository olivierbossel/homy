## ADDED Requirements

### Requirement: Edit the picture of a document
Members who can edit a document SHALL edit its file when it is a picture, as in Files. Its text SHALL be read
again after an edit.

#### Scenario: Crop a receipt
- **WHEN** a member crops the photo of a receipt in Documents and saves
- **THEN** the document shows the cropped receipt, and the search uses its new text
