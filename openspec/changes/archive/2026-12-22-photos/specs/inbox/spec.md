## ADDED Requirements

### Requirement: Photos from the inbox
The reader SHALL classify a personal photograph as kind `photo`. When Photos is on, a JPEG, PNG or
WebP read as a photo with at least the auto-file confidence SHALL be filed to Photos in the sender's
default space; review SHALL offer filing any such image to Photos in a chosen space. Other files
SHALL be refused as photos.

#### Scenario: A photo sent from Telegram
- **WHEN** a member sends a beach photo to the household bot and the reader is confident it is a photo
- **THEN** it is filed to Photos and the chat reply says it was saved to Homy's photos
