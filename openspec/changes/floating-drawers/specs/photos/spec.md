## MODIFIED Requirements

### Requirement: Photos toolbar
Photos SHALL show its views, search, slideshow and selection on one row above the photos, and the choice of
an album beside the page's title, level with its actions. On a phone the search SHALL take a row of its own, and the page
SHALL NOT scroll sideways. Every control SHALL have a name for screen readers and work with the keyboard.

#### Scenario: Many albums
- **WHEN** a member has more albums than fit the width
- **THEN** the page's header keeps its height, and every album is in the list its button opens

### Requirement: Choosing an album
Photos SHALL offer the member's albums in one list with a search, opened from a button that names the open
album, beside the page's title and in the page bar. The list SHALL show each album's cover, number of photos and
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
