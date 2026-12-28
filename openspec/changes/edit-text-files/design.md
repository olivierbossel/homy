## Decisions
- **Versions hang on the file, not on the item.** `file_versions.of_file_id` is the current file, so its
  history follows moves between apps, the Trash and restores. `files::release` frees them with it, and a
  trigger gives them the space of the file.
- **The file's id is the lock.** A save names the file it started from; the swap only happens while the item
  still has it, else the answer is 409 with the code `changed`.
- **What is kept.** The original as long as the file, and the 20 latest versions for 90 days. They count in
  the storage used. Saves of a desktop app over WebDAV within ten minutes make one version.
- **Imported folders are never changed** (existing rule): the editor offers a copy.
- **Edited scans keep what was edited.** The searchable-scan job skips a document that has versions: it would
  build the PDF again from its pictures.
- **Untrusted content.** An HTML preview is a frame without any right (`sandbox=""`) and a policy that loads
  nothing. SVG is drawn as a picture. Markdown keeps its HTML as text and doesn't load remote pictures, which
  would tell their sender that the file was read.
- **Nothing is damaged by opening.** Byte order marks and Windows line ends come back as they were, a CSV
  keeps its separator and its quotes, and text that isn't UTF-8 isn't edited.
- **Tab leaves the text**, as everywhere in Homy; ⌘[ and ⌘] indent.

## Left out
Live co-editing, Word and Excel files, visitors of share links, Inbox items before they are filed.
