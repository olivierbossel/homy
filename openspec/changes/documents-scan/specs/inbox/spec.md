## ADDED Requirements

### Requirement: Photos of paperwork are scanned
When the Documents app is on, an image item that is paperwork SHALL be turned into a scanned PDF
before it is filed, if the page's outline is found in it. An item is paperwork when the reader
classifies it as anything but a photo or, without AI, when enough text was read from it. The PDF
SHALL replace the photo, which is no longer kept. Photos and images without a page outline SHALL
stay as they were sent.

#### Scenario: A contract photographed in a chat
- **WHEN** a member sends a photo of a contract to the assistant on Telegram and the AI reads it as a contract
- **THEN** the item becomes `{name}.pdf`, a straightened scan of the page, and is filed as a PDF document

#### Scenario: A holiday photo
- **WHEN** the reader classifies an incoming image as a photo
- **THEN** the image stays as it was sent
