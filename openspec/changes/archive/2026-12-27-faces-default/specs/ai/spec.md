## ADDED Requirements
### Requirement: A new default face model
When the default face model changes, households with face data SHALL keep the model they have until
they choose another. A server whose admin deleted the default face model SHALL NOT download the new one until
the admin asks for it.

#### Scenario: A household with faces
- **WHEN** a household that chose nothing has faces found by the former default and the server is updated
- **THEN** its people keep their names, and members who keep out stay out

#### Scenario: A household without faces
- **WHEN** a household that chose nothing adds its first photos after the update
- **THEN** faces are found with the new default
