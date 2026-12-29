# A click shows a file's information in Files

## Why
In Documents, a click shows a document's information and a double click opens it. In Files a click
opened the file at once, and the information was hidden behind Options → Details.

## What Changes
- A click on a file shows its information, with an Open file button; a double click or Enter opens it.
  The same in search results and Recents. A folder still opens with one click.
- The information also has the folder, the space and a small preview of texts and PDFs, and a close button.
- Where there is no room beside the list, it is in a drawer. In Columns, it is the last column.

## Non-goals
- Space stays Quick Look in the list. Visitors' share pages don't change.

## Impact
- Specs: files.
- App: `routes/files/`, `components/item-info.tsx` (shared with Documents).
