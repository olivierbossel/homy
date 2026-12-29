# Design

## One window
`openShare(item)` opens the window over anything. The item says how it can be shared (`people`,
`link`, `lists`, `send`, `contact`); each field has its panel. A new way is a field and a panel, and
no menu changes. The window is mounted once (`ShareHost`), so menus and the palette can close.

## Links to documents
They are rows of `file_shares`: Documents already appears in the tree of Files, so a link holds the
document or the folder and resolves it as its creator sees it now.

## Changes by visitors
- `allow_edit` is off by default, and is checked on every request against what the link's creator may
  do at that moment. An imported document, or a space the creator can only read, takes no changes.
- A save says which content it started from: 409 when another came between. The earlier content stays
  as a version, and a deleted file goes to the Trash, so whoever shared can undo what a visitor did.
- A link to one file changes that file only. A link to a folder also adds, renames and deletes files;
  folders themselves stay as they are.
- Visitors don't see versions or signatures, which belong to the household.

## The name of a link
Names were first private notes. They are now shown to visitors, so names given before stay in
`label`, which only members see; a new name goes in `title` and clears it. While a link is locked,
nothing is said, not even its name.

## Email
The member names a link of theirs; the server writes its address, so nobody can make Homy send
another one. One email per person, never the password, 20 people at once and 60 an hour.

## Not done
- A link to a single photo: photos carry where they were taken. An album's link can leave it out.
- Changing an existing link to address books or calendars: they are stopped and made again.
