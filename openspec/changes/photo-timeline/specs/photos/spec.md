## ADDED Requirements

### Requirement: The whole timeline
Photos SHALL let a member reach every photo of the timeline or of an album by scrolling, whatever their
number, and SHALL load and render only those near the screen. The viewer and the slideshow SHALL go through
all of them. `GET /api/photos/sections` SHALL return the days, months or years of a timeline with their
number of photos and videos, with the same filters and order as the list, in the time zone asked for, and
SHALL count only photos the member can see.

#### Scenario: The oldest of many photos
- **WHEN** a member with more than 500 photos scrolls to the end, or presses End on a photo
- **THEN** their oldest photo is there and opens, and only a part of the photos is on the page

#### Scenario: Midnight on the first of the month
- **WHEN** a photo was taken at 00:30 on 1 June in Zurich and a device in Zurich asks for the months
- **THEN** it counts in June

#### Scenario: A link to an old photo
- **WHEN** a member follows a link to a photo older than their 500 newest
- **THEN** it opens in the viewer, with the photos before and after it

### Requirement: Going to a date
Photos SHALL show the date of the photos on screen in its bar, and SHALL offer the list of months that have
photos, with their number, from the bar and from Options. Picking one SHALL show its first photo and give it
focus.

#### Scenario: Five years back
- **WHEN** a member opens "Go to date" and picks a month of five years ago
- **THEN** the photos of that month are on screen, without scrolling through the years between
