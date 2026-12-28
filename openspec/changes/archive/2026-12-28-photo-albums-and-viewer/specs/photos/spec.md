## ADDED Requirements

### Requirement: Choosing an album
Photos SHALL offer the member's albums in one list with a search, opened from a button that names the open
album, in the toolbar and in the page bar. The list SHALL show each album's cover, number of photos and
place in its parent, and the search SHALL ignore case and accents and match the path of an album. An album
chosen from the page bar SHALL open at the top. The button SHALL be absent before the first album.

#### Scenario: A few letters
- **WHEN** a member with an album Naxos inside Grèce types "gre"
- **THEN** the list has Grèce, then Naxos with "Grèce" under it, and Enter opens the first

#### Scenario: From the middle of the page
- **WHEN** a member who scrolled down the timeline picks an album in the page bar
- **THEN** the album opens at its top

#### Scenario: An album's menu
- **WHEN** a member right-clicks or long-presses an album in the list
- **THEN** its menu opens, with edit, share, new sub-album and delete

### Requirement: Photo viewer
An open photo or video SHALL be shown alone over the dimmed page, as large as the window allows without
cropping it. Share, details, download, remove from the album and delete SHALL be on its top right corner. A
click beside the photo, Esc or a swipe down on a touch screen SHALL close it, and no close button SHALL be
visible; screen readers SHALL have one. The arrows of the keyboard and of the photo, and a swipe left or
right, SHALL go to the next and previous photo.

#### Scenario: A wide photo
- **WHEN** a member opens a photo twice as wide as high in a 1200 × 800 window
- **THEN** it takes the width of the window less a small margin, with nothing around it but the dimmed page

#### Scenario: A click on the photo
- **WHEN** a member clicks the photo, then beside it
- **THEN** the first click keeps it open and the second closes it

#### Scenario: A swipe left
- **WHEN** a member swipes the photo to the left on a phone
- **THEN** the next photo comes in from the right; on the last photo, it goes back to its place

#### Scenario: A short swipe
- **WHEN** a member drags the photo down a little and lets go
- **THEN** it goes back to its place

## MODIFIED Requirements

### Requirement: Photos toolbar
Photos SHALL show its views, search, slideshow and selection on one row above the photos, and the choice of
an album on a second row. On a phone the search SHALL take a row of its own, and the page
SHALL NOT scroll sideways. Every control SHALL have a name for screen readers and work with the keyboard.

#### Scenario: Many albums
- **WHEN** a member has more albums than fit the width
- **THEN** the toolbar keeps its height, and every album is in the list its button opens

### Requirement: Photo details
An open photo SHALL have its details in a drawer on the right, opened by a button on the photo or, on a
computer, with the photo when the member prefers so: its date, file name, size, album, space, caption,
place, document kind, tags and the people in it. The drawer SHALL make the photo smaller instead of covering
it, except on a phone. A member SHALL be able to open a person from there, say that a person is not in it,
or add one.

#### Scenario: Not this person
- **WHEN** a member says a face is not Léa
- **THEN** the face no longer belongs to Léa

#### Scenario: Details beside the photo
- **WHEN** a member opens the details on a computer
- **THEN** the whole photo stays in view, smaller, beside the drawer

### Requirement: Member Photos preferences
Each member SHALL have their own Photos preferences, kept across devices: thumbnail size (small,
medium, large), grouping (day, month, year), oldest first, hiding screenshots and documents,
details open in the viewer (off by default), when Live Photos move (hover, press, never), videos with sound,
download format (original or compatible), slideshow seconds (2 to 30) and videos, their default
space and album for uploads, On this day, a digest line for new Family photos, and hidden people.

#### Scenario: Invalid slideshow
- **WHEN** a member sets a slideshow to 1 second
- **THEN** the server answers 400

#### Scenario: Preferences stay
- **WHEN** a member groups by year and reloads the page
- **THEN** the timeline is still grouped by year
