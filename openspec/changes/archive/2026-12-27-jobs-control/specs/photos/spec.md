## MODIFIED Requirements

### Requirement: Compress the library
The owner and admins SHALL see how many photos and videos are still stored as originals and their
size, get an estimate of the space compressing them would save, and compress them in the
background after confirming that originals are replaced. The work SHALL show on the Jobs page.

#### Scenario: Estimate then compress
- **WHEN** the owner turns compression on, asks for an estimate and confirms compressing the
  library
- **THEN** the estimate shows the size after and the space saved, and once done every photo is
  stored compressed and the space saved is shown
