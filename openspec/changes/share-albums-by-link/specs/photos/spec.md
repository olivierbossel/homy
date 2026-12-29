## ADDED Requirements

### Requirement: Share an album by link
The system SHALL let a member make a link to an album they see from the album's menus, that anyone
holding it can open without an account. The member SHALL choose how long it works, a password, whether
photos can be downloaded, whether locations are removed (off by default) and, when they can edit the
album, whether visitors may add photos (off by default). Before the link is made, the window SHALL say
how many photos and sub-albums it shows, and how many of the photos only the member sees.

#### Scenario: Share with a password
- **WHEN** a member picks Share link… in an album's menu, gives a password and makes the link
- **THEN** the link is copied, and opening it asks for the password first

#### Scenario: Only view the album
- **WHEN** a member who can't edit the album makes a link to it
- **THEN** letting visitors add photos isn't offered, and the server refuses it

### Requirement: What visitors see of an album
A link to an album SHALL show the photos and videos of the album and of its sub-albums, as its creator
sees them now, whatever other albums they are in. Visitors SHALL browse sub-albums, see photos by month
and open them on the whole window, with the keyboard, buttons or swipes. Visitors SHALL NOT get people,
captions, places, spaces, members, or any photo outside the album. A link SHALL stop working while
Photos is off.

#### Scenario: A photo in two albums
- **WHEN** a photo of the shared album has another album as its home
- **THEN** visitors see it in the shared album

#### Scenario: Another photo
- **WHEN** a visitor asks for the id of a photo that isn't in the shared album or its sub-albums
- **THEN** the answer is 404

#### Scenario: Someone else's private album
- **WHEN** a sub-album is in a space the link's creator doesn't see
- **THEN** visitors don't see it either

### Requirement: Sharing without locations
When a link removes locations, no photo, video, preview, download or ZIP it sends SHALL hold where it was
taken, and photos SHALL keep their orientation. What the system can't clean SHALL NOT be sent.

#### Scenario: Download a photo
- **WHEN** a visitor downloads a photo with a position through a link that removes locations
- **THEN** the file holds no position, and shows the right way up

### Requirement: Photos from visitors
When a link lets visitors add photos, a visitor SHALL be able to send photos and videos with an optional
name. They SHALL wait, out of the album, the timeline, Files and AI, until a member who can edit the
album accepts them, which adds them to the album, or declines them, which deletes them. The album and
Today SHALL show what waits. The system SHALL refuse files that aren't photos or videos, and SHALL limit
what may wait on a link.

#### Scenario: Accept
- **WHEN** a visitor sends a photo and a member who can edit the album accepts it
- **THEN** it is in the album, and visitors of the link see it

#### Scenario: Decline
- **WHEN** a member declines a visitor's photo and confirms
- **THEN** it is deleted and never was in the album

#### Scenario: Close it again
- **WHEN** a member changes the link to no longer take photos
- **THEN** visitors can't send any, and the link's address is the same
