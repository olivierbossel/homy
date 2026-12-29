## Why
The preview of a PDF is the browser's viewer: a toolbar and a list of pages take more room than the document.
Tags are typed as words between commas, so the same tag ends up written in several ways. The top of Documents
takes three rows, and shows only the first twelve tags, one at a time.

## What Changes
- PDFs are previewed as their pages alone, as wide as there is room, with text that can be selected. A PDF that
  Homy can't open (one with a password) still gets the browser's viewer.
- Tags are chosen in a field that proposes the household's tags and makes new ones, in a document and in the Inbox.
- Documents are filtered by several tags at once, from a list with a search, with a cross to clear it.
- A click on a document shows its information, with an Open file button; a double click opens it.
- Search, folder and tags are on one row (on phones, the search is above the filters).

## Impact
- Specs: `documents`, `files`, `inbox`.
- API: `tag` of `GET /api/documents` takes several tags separated by commas. One tag works as before.
- Code: `apps/homy/src/apps/documents/`, `file-preview.tsx`, `pdf-preview.tsx`, `tags-input.tsx`, `inbox.tsx`.
