## ADDED Requirements

### Requirement: Storage quotas are enforced
Every upload SHALL be checked against its space's quota: the member's quota, or the household
default, for their own space; the Family quota for the Family space. Over the limit the server SHALL
answer 409 with the space, its usage and its limit, and say the household owner can raise it.
Content already stored in the space SHALL NOT be counted twice.

#### Scenario: Upload over the quota
- **WHEN** a member with a 100-byte quota holding 60 bytes uploads 60 more bytes of new content to their space
- **THEN** the server answers 409 saying their storage is full, and accepts it once the owner raises the quota

### Requirement: Storage overview
The household owner SHALL be able to read the size and quota of the Family space and of each
member's space, without any content. Members SHALL see their own space and the Family space in
their usage.

#### Scenario: A member asks for the overview
- **WHEN** a member who is not the owner requests the storage overview
- **THEN** the server answers 403
