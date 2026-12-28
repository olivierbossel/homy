## Why
Homy shows files but can't change them: fixing a note means downloading it, editing it elsewhere and
uploading it again. It also keeps no earlier version, so saving in place would lose the original.

## What Changes
- Files and Documents get an editor: Markdown with its preview, code with colors (HTML, CSS, JavaScript,
  TypeScript, JSX, TSX, Vue, PHP, JSON, XML, YAML, SQL, Python, Rust, shell), plain text, and CSV as a table.
- New text files and Markdown notes are written in the app.
- Every save keeps the version before it. Members see them and bring one back.
- Two people editing the same file never overwrite each other.
- Markdown and HTML files are previewed as pages, sealed from the internet and without scripts.
- Fix: a member who only reads a space can open the file of its documents.

## Impact
- Specs: `files`, `documents`.
- Code: `homy-core/src/files_edit.rs` and table `file_versions`; content and version routes of files and
  documents; `packages/core/src/hooks/file-edit.ts`, `csv.ts`; `apps/homy/src/components/editor/`.
- New packages: CodeMirror 6, `react-markdown`, `remark-gfm`, loaded when an editor or a preview opens.
- Pictures and PDFs follow in changes of their own, on the same versions.
