## Context
Documents are read by the shared reader (`reader.rs`), which returns an `Extraction`: kind, title,
date, issuer, tags and so on. `documents::index` saves it on the document. Folders form a tree per
space: Family folders have no owner, a member's private folders have that member as owner. App
settings live in `app_settings` (household row and member rows) behind the `AppSettings` trait.

## Decisions

**Who decided where a document is.** Two flags on `documents` record it:
- `folder_set_by_member` is set when the folder was chosen at upload, in the sheet, by a drag,
  by a move, or by Undo. Homy never files such a document again.
- `auto_filed` marks a folder Homy chose, so the sheet can offer Undo. Undo clears the folder and
  sets `folder_set_by_member`, so the document stays out.

`tags_set_by_member` plays the same part for tags. The migration marks existing documents that
already have a folder or tags as the member's choice.

**Rules are templates.** A rule is a path of up to 5 folders, with `{year}`, `{person}` and
`{issuer}` filled in from the document.
- A segment whose value is unknown is dropped: `Contracts/{issuer}` without an issuer gives
  `Contracts`.
- Names are cleaned of slashes and control characters, and cut at 80 characters.
- A household rule replaces the preset's for its kind. An empty rule keeps that kind out of
  folders.
- Minimal is `{year}`; Off files nothing.

**Where `{person}` comes from.** The reader now gets the household members' names, and the AI names
those a document is about (`people`). The first name that matches a member is used. Otherwise it
is the member who added the document.

**Folders are found before they are made.** A path is matched name by name, case-insensitively,
among the folders of the document's own space. A private document goes into its member's
folders, a Family document into Family folders.
- Missing folders are created only when the household allows it. Otherwise the document stays
  where it is.
- An index on `(household_id, parent_id, lower(name))` keeps this lookup cheap.

**Kind "other".** The AI receives up to 150 folder paths the member can use. It may name one of
them (`folder`). A suggestion is used only when it is exactly an existing path, so the AI never
makes folders up.

**Tags.**
- Automatic tags are, in order: the issuer, the year, then the AI's tags. They are normalised and
  capped at the household's maximum.
- Tags already on the document always stay.
- With "reuse existing tags", the AI gets the household's most used tags as candidates.

**Duplicates** are found by the blob's sha256 among the documents the uploader can see. The upload
still succeeds and returns `duplicate_of`, so the app can offer to open the other document.

**Chat filing preference.** The Inbox loads the sender's preferences:
- `review` keeps even confident documents in the member's Inbox.
- `auto_crop` off sends paperwork photos as they are.
- The scan mode is the member's own, otherwise the household's.

**Settings UI.** Each app's settings sheet has the same rows (`Group`, `Toggle`, `Choice`,
`NumberField`). They move to `components/settings-fields.tsx`, so that Documents does not import
them from Photos.

## Risks
- A wrong AI `people` or `issuer` files a document in a wrong folder. Undo takes it out, and the
  sheet always shows where a document went.
- Re-reading a document (retry) runs filing again. That only affects documents that are still
  unfiled and that no member placed.
