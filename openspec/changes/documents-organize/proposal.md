## Why
Documents can be read and found, but they still pile up in one flat list unless a member sorts
each one by hand. Most paperwork has an obvious place: a tax letter goes with the taxes of its
year, a prescription with the health papers of the person it is for. Homy knows the type, the date,
the issuer and the person once it has read a document, so it can file it. It must never undo a
choice a member made, and filing must be easy to take back. Households also file differently, and
members want their own view, so Documents needs settings at both levels.

## What Changes
- **Automatic filing**: after a document is read, Homy puts it in a folder from its type:
  `Finance/Taxes/{year}`, `Health/{person}`, `Contracts/{issuer}`… (Standard preset, folder
  names in English or French).
  - Missing folders are created in the document's space.
  - Without a type, the AI may pick one of the folders that already exist.
  - A folder a member chose is never changed. The sheet says "Filed in … · Undo".
  - "File unfiled documents" applies the rules to what is already there.
- **More kinds**: payslip, prescription, vehicle, school, travel and recipe.
- **Automatic tags**: the issuer (and the year, if the household wants it) join the AI's tags, up
  to a limit. The AI reuses the household's tags. Tags a member set are left alone.
- **Duplicates**: an upload says when the same file is already in Documents.
- **Household settings** (owner and admins):
  - filing preset (Standard, by year only, off), folder language, creating folders
  - a folder rule per type, with `{year}`, `{person}` and `{issuer}`
  - tags: issuer, year, reuse existing tags, how many
  - warn about duplicates
  - default scan colour
- **Member preferences**:
  - documents sent in a chat are filed when Homy is sure, or always wait in the Inbox
  - scan colour and page outline detection
  - list order (document date, date added, title)
  - show the folder tree
- **App**:
  - A folder tree next to the list (a sheet on phones). Documents are dragged onto folders.
  - Context menus (right click, long press) on documents and folders.
  - Settings sheet with Me and Household tabs, also reached from Settings → Apps.

## Non-goals
Entries in other apps from a document (the next change, `documents-entries`). Moving folders by
drag and drop. Filing rules by issuer or by tag.

## Impact
- Server:
  - migration `0040_documents_organize`
  - `documents::{filing, settings}`
  - reader schema (`people`, `folder`)
  - Inbox processing
  - scan pages
  - routes `/documents/settings`, `/documents/preferences`, `/documents/{id}/unfile`, `/documents/organize`, and `sort` on the list
- Client:
  - `@homy/core` documents hooks and strings
  - the Documents page, the settings sheet, and shared settings fields
  - the shadcn context menu
