## ADDED Requirements

### Requirement: Photos are a blur of themselves until loaded
Each photo and video SHALL have a ThumbHash, made with its thumbnail and sent with it in every list; album, place and event covers SHALL have theirs. Until an image is loaded, the app SHALL show that blur in its place, then fade the image in over it (at once with reduced motion). Photos processed before this existed SHALL get theirs in the background when the server starts. When a photo's file changes, its ThumbHash SHALL be made again.

#### Scenario: A slow connection
- **WHEN** a member opens Photos and the thumbnails are not loaded yet
- **THEN** each tile shows the blur of its own photo, and the photo replaces it once loaded

#### Scenario: Opening a photo
- **WHEN** a member opens a photo whose image is not loaded yet
- **THEN** the viewer shows its blur at the photo's size, without a spinner

#### Scenario: An older photo
- **WHEN** the server starts and a photo has a thumbnail but no ThumbHash
- **THEN** one is made from its thumbnail

#### Scenario: A photo still being processed
- **WHEN** a photo has no thumbnail yet
- **THEN** its tile shows a skeleton until its image is loaded
