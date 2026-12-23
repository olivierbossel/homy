## ADDED Requirements

### Requirement: Letting face recognition back in finds the member again
When a member who kept out of face recognition lets it back in, the system SHALL find their faces
again in the photos analysed with the face model, in the background, without changing other
people's faces, and SHALL then delete the signature kept while they were out.

#### Scenario: Back in after keeping out
- **WHEN** a member keeps out, a photo of them is added, and they let face recognition back in
- **THEN** their person has their faces again, in the photo added meanwhile too, other people keep
  their faces, and their signature is deleted
