# photos Specification

## Purpose
Keeps a household's photos and videos: the timeline and albums, playing and compressing them, and
finding them again by people, places, events and content.

## Requirements

### Requirement: Photo timeline
Members SHALL be able to add JPEG, PNG, WebP and HEIC images, and MP4, MOV, M4V, WebM and 3GP
videos, to Photos, in their own space or the Family space, within that space's quota. Videos MAY
be up to `HOMY_MAX_VIDEO_MB`, images up to `HOMY_MAX_UPLOAD_MB`. Other files SHALL be refused. The
timeline SHALL list visible photos and videos newest first by the date taken (or added), and
filter by space, month and album.

#### Scenario: Uploading a photo
- **WHEN** a member uploads a JPEG to the Family space
- **THEN** it is in every member's timeline, and a text file uploaded to Photos answers 400

#### Scenario: Uploading a video
- **WHEN** a member uploads an MP4
- **THEN** it is listed as a video, with its length once processed

### Requirement: Thumbnails and EXIF
After an upload, a background job SHALL make a JPEG thumbnail at most 512 pixels on its longest
side, turned upright from the EXIF orientation, and record the image size and the date taken. Until
then the thumbnail address SHALL serve the original.

#### Scenario: A rotated camera photo
- **WHEN** a 1600×900 photo with EXIF orientation 6 and date 2024:07:14 18:30:00 is uploaded by a member in Europe/Zurich
- **THEN** it is recorded as 900×1600, taken at 2024-07-14T16:30:00Z, with a 288×512 thumbnail

### Requirement: Albums
Members SHALL be able to create albums in their own space or the Family space, at the top or
inside another album they can see, up to 16 levels deep. They SHALL be able to add and remove
visible photos, and to rename, move (into another album, or to the top) and delete albums. An
album SHALL NOT move inside itself or one of its sub-albums. Deleting an album SHALL keep its
photos and move its sub-albums, and the photos filed in it, up to its parent.

#### Scenario: Sub-albums
- **WHEN** a member creates Lisbon inside Trips
- **THEN** Trips lists 1 sub-album, and moving Trips into Lisbon is refused

### Requirement: Albums count what the viewer sees
An album's count, sub-album count and cover SHALL only use photos and albums the viewer can see;
the cover MAY come from a sub-album.

#### Scenario: A Family album with a private photo
- **WHEN** the owner adds a Family photo and their private photo to a Family album
- **THEN** another adult sees the album with 1 photo

#### Scenario: A private sub-album
- **WHEN** Ana creates a private sub-album in a Family album
- **THEN** other members don't see it or its count, and can't file photos into it

### Requirement: Photos assistant tool
The assistant SHALL offer `find_photos`, which lists months and albums, or the photos of a month or
album, from what the member can see.

#### Scenario: Photos of a month
- **WHEN** a member asks the assistant for the photos of July 2024
- **THEN** `find_photos` returns the count and dates of the visible photos of 2024-07

### Requirement: HEIC photos
Photos SHALL accept HEIC/HEIF images, show them as JPEG in the timeline and lightbox, and give
the original file on download.

#### Scenario: Upload from an iPhone
- **WHEN** a member uploads `IMG_0001.HEIC` without a media type
- **THEN** it is stored as `image/heic`, its thumbnail and view are JPEG, and Download returns
  the original HEIC

#### Scenario: No converter
- **WHEN** the server has no HEIC converter
- **THEN** the photo is marked failed and its original can still be downloaded

### Requirement: On this day
The platform SHALL list the photos a member can see that were taken on today's date in earlier
years, using the member's time zone, leaving out photos that show a person the member hid, and
Today SHALL show them grouped by how many years ago unless the member turned On this day off.

#### Scenario: A photo from two years ago
- **WHEN** a ready photo was taken on this day two years ago
- **THEN** Today's Photos card shows it under "2 years ago" and opening it shows it in Photos

#### Scenario: Private photos stay private
- **WHEN** another member took a private photo on this day last year
- **THEN** it is not among the member's memories

#### Scenario: Hidden person
- **WHEN** a member hid a person who is in a photo taken on this day last year
- **THEN** the photo is not among the member's memories

### Requirement: Filing photos
Each photo SHALL have at most one home album: the album it is filed in, which is its folder on
connected storages. A member SHALL be able to file photos they can see in an album they can see.

#### Scenario: Photos added in an album
- **WHEN** a member adds photos while viewing an album
- **THEN** they are filed in that album

### Requirement: Filing photos by date
A member filing photos MAY give a pattern of `%year`, `%month`, `%month_name` and `%day`, with up
to 4 levels separated by `/`, which files each photo in sub-albums named from its date. Missing
sub-albums SHALL be created in the album's space. A photo still being processed SHALL be filed
once its date is read.

#### Scenario: File by year and month
- **WHEN** a photo taken in July 2024 is filed in Trips with `%year/%month`
- **THEN** it is in Trips › 2024 › 07, created for it, and listing Trips with its sub-albums
  includes it

#### Scenario: Unknown token
- **WHEN** a member files photos with the pattern `%week`
- **THEN** the API answers 400

### Requirement: Changing a photo's home album
Filing a photo SHALL take it out of its previous home album; filing with no album SHALL take it
out of its album. The timeline SHALL list an album's photos, with those of its sub-albums on
request.

#### Scenario: Into another album
- **WHEN** a photo filed in Trips is filed in Holidays
- **THEN** Holidays is its home album and it is out of Trips

### Requirement: Video processing
The system SHALL read a video's length, size and capture date, and make a poster used as its
thumbnail. When the original isn't playable by browsers (any codec but H.264, VP8, VP9 or AV1, or
H.264 in a QuickTime file), it SHALL make an H.264 MP4 copy to play from. Without ffmpeg, videos
SHALL be kept and downloadable without a poster, and the server SHALL say that video support is
missing. Deleting a video SHALL delete its poster, thumbnail and copy.

#### Scenario: An iPhone HEVC video
- **WHEN** a member uploads an HEVC `.MOV`
- **THEN** it plays from an H.264 MP4

#### Scenario: No ffmpeg
- **WHEN** the server has no ffmpeg and a member opens Photos with a video
- **THEN** the video is listed without a poster and the page says the server needs ffmpeg

### Requirement: Video playback
A member SHALL get, for a video or Live Photo they can see, a link that plays it without a session
for 6 hours. The link SHALL answer byte ranges with 206, the whole file without a range, and 416
past the end. A changed or expired link SHALL answer 403. Stills SHALL have no such link.

#### Scenario: Seeking in a video
- **WHEN** a player asks the link for bytes 0–99
- **THEN** it gets 206 with those 100 bytes and the file's size in `Content-Range`

#### Scenario: Another member's private video
- **WHEN** a member asks for a link to another member's private video
- **THEN** the API answers 404

### Requirement: Live Photos
A member SHALL be able to add a motion video to a still they can see, which makes it a Live
Photo; videos SHALL not get one. The app SHALL pair a still and a video uploaded together under
the same name (`IMG_1234.HEIC` and `IMG_1234.MOV`). The lightbox SHALL play the motion on hover,
press or the Live button.

#### Scenario: Uploading a Live Photo
- **WHEN** a member adds `IMG_0042.png` and `IMG_0042.MOV` together
- **THEN** one Live Photo is added, and its lightbox has a Live button that plays the motion

### Requirement: Photo analysis
Every photo, and every video's poster, SHALL be analysed in the background once processed, with
the household's choices for faces, image embeddings, tags, captions and documents. A capability
turned off in the Photos settings, or all of them when analysis is off, SHALL count as not chosen.
A perceptual hash and, except for videos, the photo's sharpness SHALL always be measured; photos
that a new version measures differently SHALL be measured again in the background after the update.

#### Scenario: Descriptions off in Photos
- **WHEN** a describer is chosen but descriptions are off in the Photos settings
- **THEN** new photos get no caption, and turning descriptions back on describes them

### Requirement: Analysis after a change
When a photo analysis choice changes, or a local model the household uses, by choice or by default,
finishes downloading, the photos not yet analysed with the current choices SHALL be analysed in
batches. A photo a member kept as a photo SHALL NOT be taken for a document again.

#### Scenario: Choice changed
- **WHEN** the owner turns captions on with a provider while photos are already in the library
- **THEN** those photos are described in the background and the count reaches all of them

#### Scenario: Default model arrives
- **WHEN** a default model finishes downloading in a household that chose nothing
- **THEN** its photos are analysed with it

### Requirement: Photo analysis queue
A model or provider that fails SHALL not stop the photo analysis queue. Faces SHALL only be
analysed with local models. Members SHALL see how many photos are analysed, and an admin SHALL be
able to queue the photos that are missing.

#### Scenario: Pending photos count
- **WHEN** a photo is still being processed
- **THEN** it counts in the total but not as analysed

### Requirement: People
Faces found in photos SHALL be grouped into people: a new face SHALL join the person of the
nearest close face on another photo, or make a new person. Grouping in a household SHALL happen
one photo at a time.

#### Scenario: Two photos of the same face
- **WHEN** two photos with the same face are analysed at the same time
- **THEN** both faces belong to one person

### Requirement: Managing people in photos
Members SHALL be able to name, hide, merge people, take a face out of a person, and link a person
to a member or a contact; when the Photos settings say only admins manage people, only the owner
and admins SHALL; guests SHALL never change people. A person's photo count and cover SHALL use
only photos the viewer can see. The owner SHALL be able to delete every face and person of the
household.

#### Scenario: Merge
- **WHEN** a member merges one person into another
- **THEN** all the faces belong to the second person and the first is gone

#### Scenario: Only the owner deletes face data
- **WHEN** a member who is not the owner asks to delete all faces
- **THEN** the server answers 403

#### Scenario: Admins manage people
- **WHEN** only admins manage people and a member names a person
- **THEN** the server answers 403

### Requirement: Places
The GPS position of a photo (EXIF) or a video (ISO 6709 tag) SHALL be stored and, while places are
on in the Photos settings, named with the nearest town within 50 km and its country, from a list
bundled with the server; no position SHALL be sent elsewhere. Turning places off SHALL clear the
names, and turning them on SHALL name the photos again. Members SHALL see the places of their photos
with counts.

#### Scenario: Photo taken in Lisbon
- **WHEN** a photo with GPS coordinates in central Lisbon is processed
- **THEN** its place is Lisbon, Portugal

#### Scenario: Places off
- **WHEN** the owner turns places off
- **THEN** no photo has a place name, and turning places on names them again

### Requirement: Events
Photos taken close together (gaps under the household's maximum gap, 8 hours by default) SHALL be
shown as an event when there are at least the household's minimum (3 by default), newest first,
with their dates, place and covers, unless events are off in the Photos settings. A member SHALL be
able to turn an event into an album.

#### Scenario: Event to album
- **WHEN** a member makes an album from an event of three photos
- **THEN** a new album holds those three photos

#### Scenario: Two-photo events
- **WHEN** the owner sets the minimum to 2 and two photos were taken an hour apart
- **THEN** they make an event

### Requirement: Photo search
Members SHALL be able to search photos by text, matching file names, captions, places, tags (in
English and French) and people's names, and, when a model on this server indexes photos,
by what the photo shows. When an online service does the visual analysis, the server's default model
SHALL still index them. Search SHALL be filterable by person, place, dates, kind and album, and SHALL return
only photos the viewer can see. When visual analysis is off, search by text SHALL be refused and its
field hidden; filters SHALL still work.

#### Scenario: Search in French
- **WHEN** a photo is tagged "dog" and a member searches "chien"
- **THEN** the photo is found

#### Scenario: No match
- **WHEN** a member searches for something no photo shows
- **THEN** no photo is returned

#### Scenario: A service tags photos
- **WHEN** an online service does the visual analysis and the default model is on the server
- **THEN** the service tags new photos, and members still search them by description

#### Scenario: Search off
- **WHEN** the owner turns visual analysis off
- **THEN** the Photos page has no search field, and opening a place still shows its photos

### Requirement: Duplicates
Near-identical photos SHALL be grouped by perceptual hash, the best (largest, then sharpest) first,
so a member can keep it and delete the others, unless these suggestions are off in the Photos
settings. When the household chose a local model for it, shots taken within a minute of each other
that the model finds almost the same SHALL be grouped too.

#### Scenario: Two sizes of the same photo
- **WHEN** the same picture is uploaded at two sizes
- **THEN** they form a group with the larger first

#### Scenario: Two shots in a row
- **WHEN** the household uses a local model for duplicates and a member takes the same view twice,
  twenty seconds apart
- **THEN** the two shots form a group; the same view taken five minutes later is not in it

#### Scenario: Suggestions off
- **WHEN** duplicate suggestions are off
- **THEN** no group is returned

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

### Requirement: Household Photos settings
The household SHALL have Photos settings, all on by default: a main analysis switch; people;
things and animals; documents and receipts; descriptions; search by content; places; events with a minimum number of
photos (2 to 50, default 3) and a maximum gap (1 to 72 hours, default 8); duplicate suggestions;
documents to the Inbox; who manages people (members or admins, default members); the default space
(Family or Mine, default Mine); the default album nesting (none by default); and video
conversion.

#### Scenario: Documents off
- **WHEN** the owner turns documents and receipts off
- **THEN** no photo is suggested or marked as a document, and photos are still tagged and searched

#### Scenario: Invalid value
- **WHEN** the owner sets the events minimum to 1
- **THEN** the server answers 400

#### Scenario: Default space
- **WHEN** nobody chose a default space and a member uploads a photo without naming a space
- **THEN** the photo is in their own space

#### Scenario: Household default is Family
- **WHEN** the household's default space is Family and a member without a preference uploads a photo
- **THEN** the photo is in the Family space

#### Scenario: Video conversion off
- **WHEN** video conversion is off and a video needs a transcode to play in browsers
- **THEN** the video is kept without a converted copy

### Requirement: Who changes the Photos settings
Every member SHALL be able to read the household's Photos settings; only the owner and admins
SHALL change them. Turning an analysis setting on SHALL analyse the photos already there. The
Photos page SHALL hide the views of features that are off.

#### Scenario: Member changes the settings
- **WHEN** a member who is not an admin saves the Photos settings
- **THEN** the server answers 403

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

### Requirement: Spaces and default space in Photos
Which spaces the Photos page shows SHALL be the member's selected spaces. A member's default space
SHALL win over their general default space, which wins over the household's Photos default.

#### Scenario: My uploads in my space
- **WHEN** a member chooses their own space and uploads without naming a space
- **THEN** the photo is private to them

### Requirement: Me in the photos
A member SHALL be able to say which person they are; a person SHALL be at most one member, and a
member at most one person. A member SHALL be able to keep out of face recognition: their faces are
deleted, new faces like theirs are not kept, their person is not listed, and no one can link them to
another person meanwhile. Guests SHALL not change who they are.

#### Scenario: Someone else's person
- **WHEN** a member says they are a person linked to another member
- **THEN** the server answers 409

#### Scenario: Keep out
- **WHEN** a member keeps out and a new photo of them is analysed
- **THEN** no face of that photo is kept and their person is not listed

### Requirement: Slideshow
Members SHALL be able to play the photos shown as a slideshow, each photo for their chosen seconds,
videos played to their end or skipped as they chose, with previous, next and pause.

#### Scenario: Slideshow moves on
- **WHEN** a member starts a slideshow of two photos at 2 seconds
- **THEN** it shows the second photo after 2 seconds

### Requirement: Compatible downloads
A download SHALL be the original file, or with the compatible format the JPEG of a HEIC photo or
the H.264 copy of a converted video.

#### Scenario: JPEG stays JPEG
- **WHEN** a member downloads a JPEG photo in the compatible format
- **THEN** they get the JPEG

### Requirement: Compressed storage
The owner and admins SHALL choose, in the household's Photos settings, whether photos and videos
are stored as they came (the default) or compressed, and how: the photo format (JPEG, WebP or
AVIF), quality 50 to 95, a longest side (2048, 3072, 4096 px or unchanged), which EXIF details
stay (all, all but the place, none), the video codec (H.264 or H.265), its CRF 18 to 34, a largest
size (720p, 1080p, 2160p or unchanged) and the sound's bitrate (96, 128 or 192 kbit/s).

#### Scenario: Members read only
- **WHEN** a member opens the Storage settings or asks for the compression status
- **THEN** the settings are read-only and the status answers 403

### Requirement: Encoders the server lacks
A compression choice the server can't encode SHALL be refused.

#### Scenario: Missing encoder
- **WHEN** the owner picks AVIF and the server's ffmpeg has no AVIF encoder
- **THEN** the server answers 400 and the app shows AVIF as not on this server

### Requirement: Compressing new photos and videos
With compression on, each new photo and video SHALL be compressed in the background, and the
compressed file SHALL replace the original only when it is smaller.

#### Scenario: A photo stored compressed
- **WHEN** compression is on and a member adds a large photo
- **THEN** the photo is stored as a smaller file in the chosen format and size, and the original is
  deleted

#### Scenario: Not smaller
- **WHEN** compressing a photo would not make it smaller
- **THEN** the original is kept

### Requirement: Phones recognise compressed photos
A compressed photo SHALL keep the hash and size of the file first uploaded, and a phone that
offers that original again SHALL be told the photo is already backed up.

#### Scenario: Phone re-sends the original
- **WHEN** a photo was compressed and the phone checks the original's hash
- **THEN** the server answers that it already has it

### Requirement: Compress the library
The owner and admins SHALL see how many photos and videos are still stored as originals and their
size, get an estimate of the space compressing them would save, and compress them in the
background after confirming that originals are replaced. The work SHALL show on the Jobs page.

#### Scenario: Estimate then compress
- **WHEN** the owner turns compression on, asks for an estimate and confirms compressing the
  library
- **THEN** the estimate shows the size after and the space saved, and once done every photo is
  stored compressed and the space saved is shown

### Requirement: Compress one photo on request
The owner and admins SHALL be able to compress one photo or video now, from its menu in Photos or
Files, with the household's compression settings, even when the household stores originals. The
original SHALL be replaced only when the result is smaller. Photos SHALL say whether they are
compressed already.

#### Scenario: Compress one while the library stays original
- **WHEN** the owner compresses one photo and the household stores originals
- **THEN** that photo is stored compressed and the others stay as they were

#### Scenario: Already compressed
- **WHEN** the owner asks again for a photo already compressed
- **THEN** the server answers 409

#### Scenario: Members
- **WHEN** a member asks to compress a photo
- **THEN** the server answers 403

### Requirement: People and duplicates have context menus
A person in Photos → People and each copy in Photos → Duplicates SHALL open a context menu by right
click or long press, with the actions the member can take on it.

#### Scenario: Name and hide a person from the menu
- **WHEN** a member who manages people right-clicks a person and picks "Name this person", then
  "Hide from People"
- **THEN** the person is named, then hidden from People

#### Scenario: Keep one copy
- **WHEN** the owner right-clicks a copy in a duplicate group and picks "Keep only this one"
- **THEN** the other copies are deleted and that copy stays

### Requirement: Places and events have context menus
A place or an event card in Photos SHALL open a context menu by right click or long press, with
Open and "Make an album".

#### Scenario: Make an album from an event's menu
- **WHEN** a member right-clicks an event and picks "Make an album"
- **THEN** an album named after the event is made with its photos, and it opens

### Requirement: Letting face recognition back in finds the member again
When a member who kept out of face recognition lets it back in, the system SHALL find their faces
again in the photos analysed with a face model still on the server, in the background, without changing
other people's faces, and SHALL then delete the signatures kept while they were out.

#### Scenario: Back in after keeping out
- **WHEN** a member keeps out, a photo of them is added, and they let face recognition back in
- **THEN** their person has their faces again, in the photo added meanwhile too, other people keep
  their faces, and their signatures are deleted

#### Scenario: Back in after a change of face model
- **WHEN** the face model changed while a member kept out, and they let face recognition back in
- **THEN** their person has their faces again

### Requirement: A Live Photo's motion is compressed with it
When a Live Photo is compressed, the system SHALL also compress its motion with the household's
video settings when that makes it smaller, keep it playable, and still recognise the original
motion when a phone sends it again.

#### Scenario: Compress a Live Photo
- **WHEN** the owner compresses a Live Photo whose motion compresses to less
- **THEN** its motion is replaced by the smaller one, it still plays, the bytes saved count in the
  compression status, and a phone checking the original motion is told it is a duplicate

### Requirement: Documents suggested without AI
When visual analysis is simple, or its model can't tell documents, each new photo and those already in the library SHALL be
checked for a printed page without AI. A photo that looks like one SHALL be suggested to the members
who see it, unless documents and receipts, or
documents to the Inbox, is off in the Photos settings, and SHALL not move by
itself. A member who can edit it SHALL be able to send it to their Inbox, which takes it out of
Photos, or keep it, after which it SHALL not be suggested again.

#### Scenario: Sent to the Inbox
- **WHEN** a member sends a suggested photo to the Inbox
- **THEN** it is in their Inbox and no longer in Photos

#### Scenario: Kept
- **WHEN** a member keeps a suggested photo and the library is analysed again
- **THEN** it is not suggested again

### Requirement: Descriptions without AI
When photo descriptions are simple, a photo without a written description SHALL be described by its
place, date and named people, in the viewer's language, when its place or someone in it is known.

#### Scenario: Known place
- **WHEN** a member opens a photo taken in Geneva
- **THEN** it is described by its town and date

### Requirement: Blurry photos
Photos where nothing is sharp SHALL be suggested, blurriest first, to members who can see them, until
one of them keeps or deletes each. A photo with a sharp subject before a blurry background SHALL NOT
be suggested. Homy SHALL NOT delete a photo by itself. Nothing SHALL be suggested when these
suggestions are off in the Photos settings.

#### Scenario: Keep
- **WHEN** a member keeps a blurry photo
- **THEN** it is not suggested to anyone again, also after another analysis

#### Scenario: Private photo
- **WHEN** a member has a blurry photo in their own space
- **THEN** it is suggested to them only

### Requirement: People named by hand
Members who manage people SHALL be able to say who is in a photo, picking someone or giving a name,
unless people are off in the Photos settings or faces are off. A name already used by a person the
member can see SHALL mean that person. People named by hand SHALL count in People, search and
filters like recognised ones, and stay when photos are analysed again. A member who keeps out of face
recognition SHALL NOT be named.

#### Scenario: The same name twice
- **WHEN** a member adds "Léa" to a photo, then "léa" to another
- **THEN** both photos are Léa's, and searching her name finds the two

#### Scenario: A member who keeps out
- **WHEN** someone adds the name of a member who keeps out of face recognition
- **THEN** the server answers 409

#### Scenario: A photo they can't change
- **WHEN** a member names someone on a photo of another member's own space
- **THEN** the server answers 404

### Requirement: Photos toolbar
Photos SHALL show its views, search, slideshow and selection on one row above the photos, and the choice of
an album beside the page's title, level with its actions. On a phone the search SHALL take a row of its own, and the page
SHALL NOT scroll sideways. Every control SHALL have a name for screen readers and work with the keyboard.

#### Scenario: Many albums
- **WHEN** a member has more albums than fit the width
- **THEN** the page's header keeps its height, and every album is in the list its button opens

### Requirement: Adding photos from a window
"Add photos" SHALL open a window that takes photos and videos only, counts a Live Photo's still and motion
as one, and names the album the photos also go into.

#### Scenario: Not a photo
- **WHEN** a member drops a text file on Photos
- **THEN** it is refused with the formats Photos takes, and nothing is added

#### Scenario: In a Family album
- **WHEN** a member opens a Family album and presses "Add photos"
- **THEN** the window starts on Family and names the album

### Requirement: People survive a change of face model
When a photo is read again for faces, with the same or another model, a face found at the same place as a
known one SHALL keep its person, and SHALL stay hidden or no one's when a member said so. A named person
the model doesn't find SHALL stay on the photo. A face close to nobody found while photos of known people are
still to be read SHALL be grouped once the library is done.

#### Scenario: Another face model
- **WHEN** the owner chooses another face model in a household with named people and corrected faces
- **THEN** once the photos are read again, the same people have the same photos and the corrections stand

#### Scenario: Photos added meanwhile
- **WHEN** a photo of Léa is added before the library is read with the new model
- **THEN** it ends up with Léa, not with a new person

### Requirement: Keeping out survives a change of face model
A member who keeps out of face recognition SHALL stay out whichever face model the household uses, in the photos
already there and in new ones. When no model on the server can tell whether a new face is theirs, it SHALL only be
kept if it belongs to someone Homy knows.

#### Scenario: Another face model
- **WHEN** a member keeps out and the owner chooses another face model, then the first one again
- **THEN** no face of theirs is kept, and other people keep theirs

#### Scenario: The former model was deleted
- **WHEN** the admin deleted the only model that knows a member who keeps out
- **THEN** faces of that member are not kept, and people Homy knows are still recognised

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

### Requirement: Photo viewer
An open photo or video SHALL be shown alone over the dimmed page, as large as the window allows without
cropping it. Share, details, download, remove from the album and delete SHALL be on its top right corner. A
click beside the photo, Esc or a swipe down on a touch screen SHALL close it, and no close button SHALL be
visible; screen readers SHALL have one. The arrows of the keyboard and of the photo, and a swipe left or
right, SHALL go to the next and previous photo. The next
photo SHALL come in from the right while the current one leaves to the left, and the previous one the other
way round; with reduced motion the photo SHALL change at once. Delete SHALL ask before deleting.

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

#### Scenario: Delete, then a change of mind
- **WHEN** a member presses Delete on an open photo, then Cancel
- **THEN** the photo is kept and stays open

#### Scenario: Next, then previous
- **WHEN** a member presses the right arrow on an open photo, then the left arrow
- **THEN** the next photo comes in from the right, then the first one comes back from the left

#### Scenario: Reduced motion
- **WHEN** a member whose system asks for less motion goes to the next photo
- **THEN** it takes the place of the current one at once

### Requirement: Photos are a blur of themselves until loaded
Each photo and video SHALL have a ThumbHash, made with its thumbnail and sent with it in every list; album, place and event covers SHALL have theirs. Until an image is loaded, the app SHALL show that blur in its place, then fade the image in over it (at once with reduced motion). Photos processed before this existed SHALL get theirs in the background when the server starts. When a photo's file changes, its ThumbHash SHALL be made again.

#### Scenario: A slow connection
- **WHEN** a member opens Photos and the thumbnails are not loaded yet
- **THEN** each tile shows the blur of its own photo, and the photo replaces it once loaded

#### Scenario: Opening a photo
- **WHEN** a member opens a photo whose image is not loaded yet
- **THEN** the viewer shows its blur at the photo's size, without a spinner

#### Scenario: An older photo
- **WHEN** the server starts and a photo has a thumbnail but no ThumbHash
- **THEN** one is made from its thumbnail

#### Scenario: A photo still being processed
- **WHEN** a photo has no thumbnail yet
- **THEN** its tile shows a skeleton until its image is loaded

### Requirement: Edit a photo
The member who added a photo SHALL be able to edit it, as long as they can edit its space: crop, straighten,
turn, mirror, and change its brightness, contrast and color. The household's owner, its admins and other
members SHALL NOT, and SHALL NOT see Edit. The edit SHALL apply to the full-size photo and keep its date,
its place, its albums and its people. Its thumbnail SHALL show the edit. A phone that sent the photo SHALL
NOT send it again. A Live Photo SHALL only be edited as a copy, without its motion. Videos SHALL NOT be
edited.

#### Scenario: Crop a photo
- **WHEN** a member crops a photo they added, and saves
- **THEN** the timeline and the viewer show the cropped photo, on the same day and in the same albums

#### Scenario: Someone else's photo
- **WHEN** the household's owner opens a photo that another member added to the Family space
- **THEN** Edit isn't offered, and the server refuses an edit

#### Scenario: Back from the Trash
- **WHEN** a photo is deleted in Files and brought back
- **THEN** the member who added it can edit it, and nobody else

### Requirement: Versions of a photo
Each edit SHALL keep the photo before it as a version, and the original as long as the photo exists. Only the
member who added the photo SHALL see its versions and bring one back.

#### Scenario: What was cut stays private
- **WHEN** a member crops a photo shared with the Family
- **THEN** the others can't open the version before the crop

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

### Requirement: The open album is in the address
The address of an open album SHALL be `/photos/<id>`, with the album's id, so that reloading, going back and opening a bookmark lead to
it. Choosing an album SHALL add a step to the history. An address that names an album the member can't
see SHALL lead to all photos and say that the album isn't there.

#### Scenario: Back to the album
- **WHEN** a member opens an album, goes to Calendar and goes back
- **THEN** the album is open

#### Scenario: From album to album
- **WHEN** a member opens Grèce, then Naxos, and goes back
- **THEN** Grèce is open

#### Scenario: A deleted album
- **WHEN** a member opens the bookmark of a deleted album
- **THEN** all photos show, and a message says the album isn't there any more
