## MODIFIED Requirements

### Requirement: Member Photos preferences
Each member SHALL have their own Photos preferences, kept across devices: thumbnail size (small,
medium, large), grouping (day, month, year), oldest first, hiding screenshots and documents,
details shown in the viewer, when Live Photos move (hover, press, never), videos with sound,
download format (original or compatible), slideshow seconds (2 to 30) and videos, their default
space and album for uploads, On this day, a digest line for new Family photos, and hidden people.
Which spaces the page shows SHALL be the member's space lens. A member's default space SHALL win
over their general default space, which wins over the household's Photos default.

#### Scenario: Invalid slideshow
- **WHEN** a member sets a slideshow to 1 second
- **THEN** the server answers 400

#### Scenario: My uploads in my space
- **WHEN** a member chooses their own space and uploads without naming a space
- **THEN** the photo is private to them

#### Scenario: Preferences stay
- **WHEN** a member groups by year and reloads the page
- **THEN** the timeline is still grouped by year
