## MODIFIED Requirements
### Requirement: Read and classify incoming files
Processing SHALL use the household's reader. When AI is configured, it SHALL extract a
classification, the issuer, the household members it is about, metadata, the text and any amounts
due. A Swiss QR-bill SHALL give exact payment data with or without AI. When AI is off and there is
no QR-bill, simple rules SHALL suggest what they find in the text, marked as read without AI, and the
item SHALL go to `review` whatever the household lets Homy file. When they can't tell what it is, it
SHALL go there without suggestions.

#### Scenario: AI off
- **WHEN** a photo without text is processed and AI is off
- **THEN** its status becomes `review` and it has no extraction

#### Scenario: A bill without AI
- **WHEN** AI is off and an electricity bill's text says `Total à payer CHF 1'243.15` and `Payable jusqu'au 02.01.2027`
- **THEN** the item waits in `review` as an invoice with that amount and due date, and says to check it

#### Scenario: Text read locally
- **WHEN** `document_text` uses a local OCR model and a photo with enough text arrives
- **THEN** only its text is sent to the AI to classify it
