## ADDED Requirements

### Requirement: Nothing jumps
Whatever appears, leaves, turns or changes place on a page SHALL move there, with one timing shared by the
whole app. What moves because of something else SHALL move in step with it. What is leaving SHALL be out of
reach of the pointer, the keyboard and screen readers. With reduced motion everything SHALL be in its place
at once.

#### Scenario: The folders make room for the bar
- **WHEN** a member scrolls down Documents on a computer and the slim bar slides in
- **THEN** the folders beside the documents slide down with it, and back up when it leaves

#### Scenario: Photos picked
- **WHEN** a member picks a first photo, then stops picking
- **THEN** the bar of what to do with them slides in, then out, and can't be used while it leaves

#### Scenario: Reduced motion
- **WHEN** the member's device asks for reduced motion
- **THEN** the folders and the bars are in their place without moving
