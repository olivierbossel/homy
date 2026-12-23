## MODIFIED Requirements

### Requirement: Read and classify incoming files
Processing SHALL use the household's reader. When AI is configured, it SHALL extract a
classification, the issuer, metadata, the text and any amounts due. A Swiss QR-bill SHALL give
exact payment data with or without AI. When AI is off and there is no QR-bill, the item SHALL go to
`review` without suggestions.

#### Scenario: AI off
- **WHEN** an item is processed and AI is off
- **THEN** its status becomes `review` and it has no extraction

#### Scenario: Confident non-money document
- **WHEN** the extraction has confidence ≥ 0.9 and its kind is not invoice or receipt
- **THEN** the item is filed as a document automatically

#### Scenario: Text read locally
- **WHEN** `document_text` uses a local OCR model and a photo with enough text arrives
- **THEN** only its text is sent to the AI to classify it
