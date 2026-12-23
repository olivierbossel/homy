## MODIFIED Requirements

### Requirement: Read and classify incoming files
Processing SHALL use the household's reader. When AI is configured, it SHALL extract a
classification, the issuer, the household members it is about, metadata, the text and any amounts
due. A Swiss QR-bill SHALL give exact payment data with or without AI. When AI is off and there is
no QR-bill, the item SHALL go to `review` without suggestions. A confident item SHALL be filed
automatically only when its member lets Homy file what they send. A member who chose to review
everything SHALL find every item in their Inbox.

#### Scenario: AI off
- **WHEN** an item is processed and AI is off
- **THEN** its status becomes `review` and it has no extraction

#### Scenario: Confident non-money document
- **WHEN** the extraction has confidence ≥ 0.9, its kind is not invoice or receipt, and its member lets Homy file
- **THEN** the item is filed as a document automatically

#### Scenario: A member who reviews everything
- **WHEN** a confident contract arrives from a member who chose to review everything
- **THEN** the item waits in their Inbox with status `review`

#### Scenario: Text read locally
- **WHEN** `document_text` uses a local OCR model and a photo with enough text arrives
- **THEN** only its text is sent to the AI to classify it
